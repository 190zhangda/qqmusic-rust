//! 音频播放：下载（或读缓存）→ ekey 解密 → rodio 输出。
//!
//! 播放全部在后台线程进行，UI 只读取共享状态，避免阻塞渲染。

use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{bail, Context as _, Result};
use rodio::{Decoder, OutputStream, Sink, Source};

use crate::settings::Settings;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlaybackState {
    #[default]
    Idle,
    Loading,
    Playing,
    Paused,
    Stopped,
}

impl PlaybackState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "未播放",
            Self::Loading => "加载中…",
            Self::Playing => "正在播放",
            Self::Paused => "已暂停",
            Self::Stopped => "已停止",
        }
    }

    pub fn is_active(self) -> bool {
        matches!(self, Self::Playing | Self::Paused)
    }
}

/// UI 线程读取的播放快照。
#[derive(Clone, Debug)]
pub struct PlaybackSnapshot {
    pub state: PlaybackState,
    pub title: String,
    pub artists: String,
    pub quality: String,
    pub cover_url: Option<String>,
    pub position: Duration,
    pub duration: Duration,
    pub volume: f32,
    pub error: Option<String>,
    pub from_cache: bool,
    pub busy: bool,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            state: PlaybackState::Idle,
            title: String::new(),
            artists: String::new(),
            quality: String::new(),
            cover_url: None,
            position: Duration::ZERO,
            duration: Duration::ZERO,
            volume: 0.8,
            error: None,
            from_cache: false,
            busy: false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct TrackMeta {
    pub title: String,
    pub artists: String,
    pub quality: String,
    pub cover_url: Option<String>,
}

pub struct PlayRequest {
    pub cache_path: PathBuf,
    pub url: String,
    pub fallback_urls: Vec<String>,
    pub ekey: Option<String>,
    pub meta: TrackMeta,
}

enum Command {
    Play(Box<PlayRequest>),
    Pause,
    Resume,
    Stop,
    Seek(Duration),
    SetVolume(f32),
    Shutdown,
}

pub struct AudioPlayer {
    tx: Sender<Command>,
    shared: Arc<SharedState>,
    join: Option<std::thread::JoinHandle<()>>,
}

struct SharedState {
    snapshot: Mutex<PlaybackSnapshot>,
    ended: AtomicBool,
}

impl AudioPlayer {
    pub fn new() -> Self {
        let shared = Arc::new(SharedState {
            snapshot: Mutex::new(PlaybackSnapshot::default()),
            ended: AtomicBool::new(false),
        });
        let (tx, rx) = mpsc::channel();
        let thread_shared = shared.clone();
        let join = std::thread::Builder::new()
            .name("qqmusic-audio".to_owned())
            .spawn(move || audio_loop(rx, thread_shared))
            .ok();

        Self {
            tx,
            shared,
            join,
        }
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.shared
            .snapshot
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    /// 如果播放已自然结束，返回 true 并清除标记。
    pub fn take_ended(&self) -> bool {
        self.shared.ended.swap(false, Ordering::SeqCst)
    }

    pub fn play(&self, request: PlayRequest) {
        let _ = self.tx.send(Command::Play(Box::new(request)));
    }

    pub fn pause(&self) {
        let _ = self.tx.send(Command::Pause);
    }

    pub fn resume(&self) {
        let _ = self.tx.send(Command::Resume);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(Command::Stop);
    }

    pub fn seek(&self, position: Duration) {
        let _ = self.tx.send(Command::Seek(position));
    }

    pub fn set_volume(&self, volume: f32) {
        let _ = self.tx.send(Command::SetVolume(volume));
    }
}

impl Drop for AudioPlayer {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

fn audio_loop(rx: Receiver<Command>, shared: Arc<SharedState>) {
    let (_stream, stream_handle) = match OutputStream::try_default() {
        Ok(pair) => pair,
        Err(err) => {
            set_error(&shared, format!("无法打开音频输出设备：{err}"));
            while rx.recv().is_ok() {}
            return;
        }
    };
    let sink = match Sink::try_new(&stream_handle) {
        Ok(sink) => sink,
        Err(err) => {
            set_error(&shared, format!("无法创建音频输出流：{err}"));
            while rx.recv().is_ok() {}
            return;
        }
    };
    sink.set_volume(0.8);

    let mut current: Option<CurrentTrack> = None;
    let mut volume = 0.8_f32;

    while let Ok(command) = rx.recv() {
        match command {
            Command::Play(request) => {
                sink.stop();
                sink.set_volume(volume);
                set_loading(&shared, &request.meta);
                current = None;

                match load_source(&request) {
                    Ok((source, duration, from_cache)) => {
                        sink.append(source);
                        sink.play();
                        current = Some(CurrentTrack { duration, from_cache });
                        if let Ok(mut guard) = shared.snapshot.lock() {
                            guard.state = PlaybackState::Playing;
                            guard.duration = duration;
                            guard.from_cache = from_cache;
                            guard.busy = false;
                        }
                    }
                    Err(err) => {
                        set_error(&shared, format!("{err:#}"));
                    }
                }
            }
            Command::Pause => {
                sink.pause();
                if let Ok(mut guard) = shared.snapshot.lock() {
                    guard.state = PlaybackState::Paused;
                }
            }
            Command::Resume => {
                sink.play();
                if let Ok(mut guard) = shared.snapshot.lock() {
                    guard.state = PlaybackState::Playing;
                }
            }
            Command::Stop => {
                sink.stop();
                current = None;
                if let Ok(mut guard) = shared.snapshot.lock() {
                    guard.state = PlaybackState::Stopped;
                    guard.position = Duration::ZERO;
                }
            }
            Command::Seek(position) => {
                let _ = sink.try_seek(position);
            }
            Command::SetVolume(next) => {
                volume = next.clamp(0.0, 1.0);
                sink.set_volume(volume);
                if let Ok(mut guard) = shared.snapshot.lock() {
                    guard.volume = volume;
                }
            }
            Command::Shutdown => {
                sink.stop();
                break;
            }
        }

        // 播放状态轮询与自然结束检测。
        if let Some(track) = &current {
            let position = sink.get_pos();
            let ended = sink.empty();
            if let Ok(mut guard) = shared.snapshot.lock() {
                guard.position = position;
                guard.duration = track.duration;
                guard.from_cache = track.from_cache;
                if ended && guard.state == PlaybackState::Playing {
                    guard.state = PlaybackState::Stopped;
                }
            }
            if ended {
                shared.ended.store(true, Ordering::SeqCst);
                current = None;
            }
        }
    }
}

struct CurrentTrack {
    duration: Duration,
    from_cache: bool,
}

fn set_loading(shared: &Arc<SharedState>, meta: &TrackMeta) {
    if let Ok(mut guard) = shared.snapshot.lock() {
        guard.state = PlaybackState::Loading;
        guard.title = meta.title.clone();
        guard.artists = meta.artists.clone();
        guard.quality = meta.quality.clone();
        guard.cover_url = meta.cover_url.clone();
        guard.position = Duration::ZERO;
        guard.duration = Duration::ZERO;
        guard.error = None;
        guard.busy = true;
    }
}

fn set_error(shared: &Arc<SharedState>, message: String) {
    if let Ok(mut guard) = shared.snapshot.lock() {
        guard.state = PlaybackState::Stopped;
        guard.error = Some(message);
        guard.busy = false;
    }
}

fn load_source(request: &PlayRequest) -> Result<(Decoder<std::io::Cursor<Vec<u8>>>, Duration, bool)> {
    if let Some(cached) = open_cached(&request.cache_path, request.ekey.as_deref())? {
        return Ok((cached.0, cached.1, true));
    }

    let mut errors = Vec::new();
    let mut urls = vec![request.url.clone()];
    urls.extend(request.fallback_urls.iter().cloned());
    for candidate in urls {
        match download_and_decode(&candidate, &request.cache_path, request.ekey.as_deref()) {
            Ok((source, duration)) => return Ok((source, duration, false)),
            Err(err) => errors.push(format!("{candidate} => {err:#}")),
        }
    }
    bail!("所有播放地址都失败了：{}", errors.join("; "))
}

/// 打开缓存（若存在且可解码）。
fn open_cached(
    path: &Path,
    ekey: Option<&str>,
) -> Result<Option<(Decoder<std::io::Cursor<Vec<u8>>>, Duration)>> {
    if !path.is_file() {
        return Ok(None);
    }
    let meta = std::fs::metadata(path)?;
    if meta.len() < 1024 {
        return Ok(None);
    }
    let file = File::open(path)?;

    let data = if let Some(ekey) = ekey {
        // 加密缓存：整文件解密后再交给解码器。
        let cipher = qqmusic_decrypt::QmcCipher::from_ekey(ekey)
            .map_err(|err| anyhow::anyhow!("{err}"))?;
        let mut reader =
            qqmusic_decrypt::DecryptReader::new(BufReader::new(file), cipher, meta.len());
        let mut buffer = Vec::with_capacity(meta.len() as usize);
        reader.read_to_end(&mut buffer)?;
        strip_musicex(buffer)
    } else {
        let mut buffer = Vec::with_capacity(meta.len() as usize);
        BufReader::new(file).read_to_end(&mut buffer)?;
        buffer
    };

    let source = Decoder::new(std::io::Cursor::new(data))?;
    let duration = source.total_duration().unwrap_or(Duration::ZERO);
    Ok(Some((source, duration)))
}

fn download_and_decode(
    url: &str,
    cache_path: &Path,
    ekey: Option<&str>,
) -> Result<(Decoder<std::io::Cursor<Vec<u8>>>, Duration)> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(120))
        .connect_timeout(Duration::from_secs(15))
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
             (KHTML, like Gecko) Chrome/131.0 Safari/537.36",
        )
        .build()?;
    let response = client
        .get(url)
        .header("Referer", "https://y.qq.com/")
        .send()
        .context("音频下载请求失败")?
        .error_for_status()
        .context("音频下载被拒绝")?;
    let bytes = response.bytes().context("读取音频数据失败")?.to_vec();
    if bytes.len() < 4096 {
        bail!("音频数据过小（{} 字节）", bytes.len());
    }

    let decoded_bytes = match ekey {
        Some(ekey) => {
            let mut data = bytes.clone();
            let mut cipher = qqmusic_decrypt::QmcCipher::from_ekey(ekey)
                .map_err(|err| anyhow::anyhow!("{err}"))?;
            cipher.decrypt(&mut data, 0);
            strip_musicex(data)
        }
        None => bytes.clone(),
    };

    // 解码器在内存中解析；Cursor 同时支持 Read/Seek。
    let source = Decoder::new(std::io::Cursor::new(decoded_bytes))
        .context("无法解码音频（格式不支持或文件损坏）")?;
    let duration = source.total_duration().unwrap_or(Duration::ZERO);

    // 写入缓存（失败不影响播放）。
    if let Some(dir) = cache_path.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    if let Ok(mut out) = File::create(cache_path) {
        let _ = out.write_all(&bytes);
    }

    Ok((source, duration))
}

/// 去掉 musicex 尾部（若存在），返回纯音频数据。
fn strip_musicex(mut data: Vec<u8>) -> Vec<u8> {
    match qqmusic_decrypt::parse_musicex(&data) {
        Ok(info) => {
            let len = info.audio_len as usize;
            if len <= data.len() {
                data.truncate(len);
            }
        }
        Err(_) => {}
    }
    data
}

/// 简易缓存清理：超出上限时按修改时间删除最旧文件。
pub fn enforce_cache_limit(dir: &Path, limit_mb: u64) {
    if limit_mb == 0 || !dir.is_dir() {
        return;
    }
    let limit = limit_mb * 1024 * 1024;
    let mut entries = Vec::new();
    let mut total = 0_u64;
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        total += meta.len();
        let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
        entries.push((modified, path, meta.len()));
    }
    if total <= limit {
        return;
    }
    entries.sort_by_key(|(modified, _, _)| *modified);
    for (_, path, size) in entries {
        if total <= limit {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
}

#[allow(dead_code)]
fn _settings(_: &Settings) {}
