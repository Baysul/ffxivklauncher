//! The artwork and the logo. They come from the official servers and are only kept in the cache.
use crate::{
    backdrops::{BACKDROPS, Backdrop, about},
    settings::{self, Art},
};
use anyhow::{Context as _, Result, bail, ensure};
use gpui::RenderImage;
use sha2::{Digest as _, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read as _, Seek as _, Write as _},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::Duration,
};
use tempfile::NamedTempFile;

const SOURCE: &str = "https://image.ff14.co.kr/launcher/2026/img/bg/261124/";
const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
/// Goes up when `cut` changes, so that the small versions are made again.
const CUT: u32 = 1;

/// A video of the Korean launcher, and which part of it the window shows.
struct Original {
    file: &'static str,
    size: u64,
    sha256: &'static str,
    /// The width that it is scaled to. The window shows 1280 of it, from the left edge.
    width: u32,
    /// Where the window's top is in the scaled video.
    top: u32,
}

/// How much is downloaded for the animation. None: it is only a still picture.
pub fn video_size(art: Art) -> Option<u64> {
    original(art).map(|video| video.size)
}

/// None: it is only a still picture.
fn original(art: Art) -> Option<Original> {
    Some(match art {
        Art::Erenville => Original {
            file: "Erenville%203x4.webm",
            size: 55_420_394,
            sha256: "98b9294bd2eb4523e658531d9ab51a8661407dc9b5d0257a24f9571973bb67f9",
            width: 1640,
            top: 400,
        },
        Art::Graha => Original {
            file: "Graha%203x4.webm",
            size: 44_272_453,
            sha256: "6e350b76497e2f515e0ea955fb865a91e0384efcae9f6614ad43692a64304d2f",
            width: 1280,
            top: 500,
        },
        Art::Krile => Original {
            file: "Krile%20-%203x4%20Full%20Res.webm",
            size: 105_647_997,
            sha256: "1e7609030695db41f1633bdb8be1e00947a7546f77a3b26db69bef74979c535a",
            width: 1280,
            top: 850,
        },
        _ => return None,
    })
}

pub fn is_animated(art: Art) -> bool {
    original(art).is_some()
}

/// A file that is used as it comes from the network.
struct Picture {
    /// Its name in the cache.
    name: String,
    url: String,
    size: u64,
    sha256: &'static str,
}

fn logo() -> Picture {
    Picture {
        name: "logo.png".into(),
        url: "https://shared.steamstatic.com/store_item_assets/steam/apps/39210/logo.png".into(),
        size: 85_607,
        sha256: "1b8b5430feeeabbe0c5b6cab7005a8af5a66479f15a2136dafa005da2ca04a15",
    }
}

fn still(art: Art) -> Picture {
    let about = about(art);
    Picture {
        name: format!("still-{art:?}.jpg"),
        url: format!("{SOURCE}{}", about.file),
        size: about.size,
        sha256: about.sha256,
    }
}

impl Picture {
    fn cached(&self) -> Option<PathBuf> {
        let path = folder().join(&self.name);
        let size = fs::metadata(&path).map_or(0, |file| file.len());
        (size == self.size).then_some(path)
    }

    fn fetch(&self) -> Result<()> {
        if self.cached().is_some() {
            return Ok(());
        }
        settings::create_dir(&folder())?;
        let never = AtomicBool::new(false);
        let mut file = download(&self.url, self.size, self.sha256, &never)?;
        let mut named = NamedTempFile::new_in(folder())?;
        io::copy(&mut file, &mut named)?;
        named.persist(folder().join(&self.name))?;
        Ok(())
    }
}

/// The width of the small versions of the still pictures.
pub const SMALL: u32 = 640;

/// For the picker: reading 24 pictures in full would take long and fill the memory.
fn small_name(art: Art) -> PathBuf {
    folder().join(format!("small-{art:?}.jpg"))
}

/// Downloads the picture and makes its small version, as far as they are missing.
fn fetch_still(art: Art) -> Result<()> {
    let picture = still(art);
    picture.fetch()?;
    let small = small_name(art);
    if is_filled(&small) {
        return Ok(());
    }
    let whole = image::open(folder().join(&picture.name))?;
    let filter = image::imageops::FilterType::CatmullRom;
    let mut named = NamedTempFile::new_in(folder())?;
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut named, 90);
    whole
        .resize(SMALL, SMALL, filter)
        .into_rgb8()
        .write_with_encoder(encoder)?;
    named.persist(small)?;
    Ok(())
}

fn is_filled(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|file| file.len() > 0)
}

/// The pictures that are in the cache.
#[derive(Clone, Default)]
pub struct Pictures {
    pub logo: Option<PathBuf>,
    smalls: Vec<Option<PathBuf>>,
}

impl Pictures {
    /// Only asks for the files' sizes, so it can be called while drawing.
    pub fn cached() -> Self {
        let small = |about: &Backdrop| {
            still(about.art).cached()?;
            Some(small_name(about.art)).filter(|path| is_filled(path))
        };
        Self {
            logo: logo().cached(),
            smalls: BACKDROPS.iter().map(small).collect(),
        }
    }

    pub fn small(&self, art: Art) -> Option<&Path> {
        self.smalls.get(art as usize)?.as_deref()
    }

    /// Whether nothing has to be downloaded.
    pub fn complete(&self) -> bool {
        self.logo.is_some() && self.smalls.iter().all(Option::is_some)
    }
}

/// Downloads the logo and the still pictures that are missing, 20 MB in all, and reports each one.
/// The chosen one comes first. Blocking; stops when nobody listens anymore.
pub fn fetch_pictures(chosen: Art, arrived: &async_channel::Sender<()>) {
    let report = |name: &str, result: Result<()>| {
        if let Err(error) = result {
            eprintln!("{name} cannot be downloaded: {error:#}");
        }
        arrived.send_blocking(()).is_ok()
    };
    thread::scope(|scope| {
        scope.spawn(|| report("The logo", logo().fetch()));
        report("The background", fetch_still(chosen));
    });
    let others = BACKDROPS.iter().filter(|about| about.art != chosen);
    let others = Mutex::new(others);
    let next = || others.lock().ok()?.next();
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some(about) = next() {
                    if !report(&format!("{:?}", about.art), fetch_still(about.art)) {
                        return;
                    }
                }
            });
        }
    });
}

/// The picture for the window while the video does not play, ready to be drawn. Blocking.
///
/// If there is a video, it is its first picture, so that nothing jumps when it starts.
pub fn read(art: Art) -> Result<Shown> {
    let first = cached(art).map(|video| first_name(&video));
    let first = first.filter(|path| is_filled(path));
    let is_still = first.is_none();
    let path = match first {
        Some(path) => path,
        None => still(art).cached().context("not downloaded yet")?,
    };
    let mut picture = image::open(path)?.into_rgba8();
    for pixel in picture.pixels_mut() {
        // GPUI wants blue first.
        pixel.0.swap(0, 2);
    }
    Ok(Shown {
        art,
        is_still,
        image: Arc::new(RenderImage::new([image::Frame::new(picture)])),
    })
}

/// What fills the window.
#[derive(Clone)]
pub struct Shown {
    pub art: Art,
    /// The whole picture. The videos are cut to the window already.
    pub is_still: bool,
    pub image: Arc<RenderImage>,
}

/// Saves the first picture of the video in the cache, if that has not been done. Blocking.
pub fn save_first(art: Art) -> Result<()> {
    let Some(video) = cached(art) else {
        return Ok(());
    };
    let path = first_name(&video);
    if is_filled(&path) {
        return Ok(());
    }
    let named = NamedTempFile::new_in(folder())?;
    let status = ffmpeg()
        .args(["-y", "-i"])
        .arg(&video)
        .args(["-frames:v", "1", "-q:v", "2", "-f", "mjpeg", "pipe:1"])
        .stdin(Stdio::null())
        .stdout(named.reopen()?)
        .status()
        .context(NO_FFMPEG)?;
    ensure!(
        status.success() && named.as_file().metadata()?.len() > 0,
        "FFmpeg cannot read the artwork: {status}"
    );
    named.persist(path)?;
    Ok(())
}

fn first_name(video: &Path) -> PathBuf {
    video.with_extension("jpg")
}

/// Whether FFmpeg is installed, which cuts and plays the videos.
pub fn can_play() -> bool {
    let version = Command::new("ffmpeg")
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    version.is_ok_and(|status| status.success())
}

/// The small version in the cache, if it is there and intact.
pub fn cached(art: Art) -> Option<PathBuf> {
    small_versions(art).into_iter().find(|path| {
        let size = fs::metadata(path).map_or(0, |file| file.len());
        size > 0 && file_name(path) == video_name(art, size)
    })
}

/// Downloads and cuts it. Blocking; stops soon after `cancelled` returns true.
pub fn fetch(art: Art, cancelled: &dyn Fn() -> bool) -> Result<PathBuf> {
    if let Some(path) = cached(art) {
        return Ok(path);
    }
    let original = original(art).context("This background does not move")?;
    ensure!(can_play(), NO_FFMPEG);
    let (width, top) = (original.width, original.top);
    settings::create_dir(&folder())?;
    // On a thread of its own, because a read from the network can take long to give up.
    let stop = Arc::new(AtomicBool::new(false));
    let (sender, receiver) = mpsc::channel();
    thread::Builder::new().spawn({
        let stop = stop.clone();
        move || {
            let Original {
                file, size, sha256, ..
            } = original;
            sender.send(download(&format!("{SOURCE}{file}"), size, sha256, &stop))
        }
    })?;
    let video = loop {
        match receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(video) => break video.context("The artwork cannot be downloaded")?,
            Err(RecvTimeoutError::Timeout) if cancelled() => {
                stop.store(true, Ordering::Relaxed);
                bail!("Cancelled");
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => bail!("The download ended without a result"),
        }
    };
    let small = cut(video, width, top, cancelled)?;
    keep(art, small)
}

/// Into a file without a name, which is gone when we are done with it, whatever happens.
fn download(url: &str, right_size: u64, sha256: &str, stop: &AtomicBool) -> Result<File> {
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(20))
        // For each read, not for the whole download.
        .timeout(Duration::from_secs(30))
        .build()?;
    let mut response = client.get(url).send()?.error_for_status()?;
    let mut file = tempfile::tempfile_in(folder())?;
    let mut hash = Sha256::new();
    let mut size = 0;
    let mut data = vec![0; 1 << 16];
    loop {
        ensure!(!stop.load(Ordering::Relaxed), "Cancelled");
        let read = response.read(&mut data)?;
        if read == 0 {
            break;
        }
        size += read as u64;
        ensure!(size <= right_size, "Another file is at this address now");
        hash.update(&data[..read]);
        file.write_all(&data[..read])?;
    }
    ensure!(
        size == right_size && hex::encode(hash.finalize()) == sha256,
        "Another file is at this address now, or it is incomplete"
    );
    file.rewind()?;
    Ok(file)
}

/// Keeps the whole length and the 30 frames per second: the originals are made to loop.
fn cut(video: File, width: u32, top: u32, cancelled: &dyn Fn() -> bool) -> Result<File> {
    let small = tempfile::tempfile_in(folder())?;
    let filter = format!("scale={width}:-2:flags=lanczos,crop={WIDTH}:{HEIGHT}:0:{top}");
    let mut child = ffmpeg()
        .args(["-y", "-i", "pipe:0", "-map", "0:v:0", "-vf", &filter])
        .args(["-r", "30", "-threads", "4", "-c:v", "libx264"])
        .args(["-preset", "veryfast", "-crf", "17", "-pix_fmt", "yuv420p"])
        // By this name it can go back in the file, which MP4 needs and a pipe does not allow.
        .args(["-f", "mp4", "/proc/self/fd/1"])
        .stdin(video)
        .stdout(small.try_clone()?)
        .spawn()
        .context(NO_FFMPEG)?;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if cancelled() {
            stop(&mut child);
            bail!("Cancelled");
        }
        thread::sleep(Duration::from_millis(50));
    };
    ensure!(status.success(), "FFmpeg cannot cut the artwork: {status}");
    Ok(small)
}

/// Gives the finished file its name, and removes older ones.
fn keep(art: Art, mut small: File) -> Result<PathBuf> {
    let old = small_versions(art);
    small.rewind()?;
    let mut named = NamedTempFile::new_in(folder())?;
    let size = io::copy(&mut small, &mut named)?;
    ensure!(size > 0, "FFmpeg made an empty file");
    named.as_file().sync_all()?;
    let path = folder().join(video_name(art, size));
    named.persist(&path)?;
    for old in old.iter().filter(|old| **old != path) {
        let _ = fs::remove_file(old);
    }
    Ok(path)
}

fn folder() -> PathBuf {
    settings::cache_dir().join("art")
}

/// With the size in the name, a file that was cut off is noticed.
fn video_name(art: Art, size: u64) -> String {
    format!("{art:?}-{CUT}-{size}.mp4")
}

/// All of this art, also damaged ones and ones from another version of the launcher.
fn small_versions(art: Art) -> Vec<PathBuf> {
    let start = format!("{art:?}-");
    let entries = fs::read_dir(folder()).into_iter().flatten().flatten();
    let paths = entries.map(|entry| entry.path());
    paths
        .filter(|path| file_name(path).starts_with(&start))
        .collect()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// Decodes in a loop at 30 frames per second until the receiver is gone. Blocking.
///
/// The channel should hold one frame: a frame is 3.7 MB, and a full channel makes FFmpeg wait.
pub fn play(file: &Path, frames: &async_channel::Sender<Arc<RenderImage>>) -> Result<()> {
    let mut child = ffmpeg()
        .args(["-stream_loop", "-1", "-re", "-threads", "2", "-i"])
        .arg(file)
        .args(["-map", "0:v:0", "-pix_fmt", "bgra", "-f", "rawvideo"])
        .arg("pipe:1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .context(NO_FFMPEG)?;
    let result = send_frames(&mut child, frames);
    stop(&mut child);
    result
}

fn send_frames(child: &mut Child, frames: &async_channel::Sender<Arc<RenderImage>>) -> Result<()> {
    let mut output = child.stdout.take().context("no output")?;
    loop {
        // GPUI takes blue, green, red, alpha, in spite of the type's name.
        let mut frame = image::RgbaImage::new(WIDTH, HEIGHT);
        output
            .read_exact(&mut frame)
            .context("FFmpeg stopped playing the artwork")?;
        let frame = RenderImage::new([image::Frame::new(frame)]);
        if frames.send_blocking(Arc::new(frame)).is_err() {
            return Ok(());
        }
    }
}

const NO_FFMPEG: &str = "FFmpeg cannot be started. It is needed for the animated artwork";

fn ffmpeg() -> Command {
    let mut command = Command::new("ffmpeg");
    command.args(["-nostdin", "-loglevel", "error"]);
    command
}

fn stop(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}
