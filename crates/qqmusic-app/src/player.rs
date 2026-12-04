//! 音频播放引擎：下载/缓存 → ekey 解密 → 均衡器 → rodio 输出。
//!
//! 播放完全在后台线程进行，UI 只读取快照，避免阻塞渲染。

use std::fs::File;
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{bail, Context as _, Result};
use rodio::{Decoder, OutputStream, Sink, Source};

use crate::equalizer::{EqSettings, EqSource};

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
}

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
    pub progress: f32,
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
            progress: 0.0,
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
    SetEq(Box<EqSettings>),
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
        Self { tx, shared, join }
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.shared
            .snapshot
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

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

    pub fn set_eq(&self, settings: EqSettings) {
        let _ = self.tx.send(Command::SetEq(Box::new(settings)));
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

    let mut eq = EqSettings::default();
    let mut current: Option<CurrentTrack> = None;
    let mut volume = 0.8_f32;

    while let Ok(command) = rx.recv() {
        match command {
            Command::Play(request) => {
                sink.stop();
                sink.set_volume(volume);
                set_loading(&shared, &request.meta);
                current = None;

                match load_source(&request, &eq) {
                    Ok(loaded) => {
                        sink.append(loaded.source);
                        // 稍微压低起始音量，避免开头爆音。
                        sink.set_volume(volume * 0.6);
                        sink.play();
                        current = Some(CurrentTrack {
                            duration: loaded.duration,
                            from_cache: loaded.from_cache,
                        });
                        if let Ok(mut guard) = shared.snapshot.lock() {
                            guard.state = PlaybackState::Playing;
                            guard.duration = loaded.duration;
                            guard.from_cache = loaded.from_cache;
                            guard.busy = false;
                        }
                    }
                    Err(err) => set_error(&shared, format!("{err:#}")),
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
                    guard.progress = 0.0;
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
            Command::SetEq(next) => {
                eq = *next;
            }
            Command::Shutdown => {
                sink.stop();
                break;
            }
        }

        if let Some(track) = &current {
            let position = sink.get_pos();
            let ended = sink.empty();
            if let Ok(mut guard) = shared.snapshot.lock() {
                guard.position = position;
                guard.duration = track.duration;
                guard.from_cache = track.from_cache;
                guard.progress = if track.duration.is_zero() {
                    0.0
                } else {
                    (position.as_secs_f32() / track.duration.as_secs_f32()).clamp(0.0, 1.0)
                };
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

struct LoadedSource {
    source: Box<dyn Source<Item = f32> + Send>,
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
        guard.progress = 0.0;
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

/// 把音频数据解码并包上均衡器。
fn build_source(
    data: Vec<u8>,
    eq: &EqSettings,
) -> Result<(Box<dyn Source<Item = f32> + Send>, Duration)> {
    let decoder = Decoder::new(std::io::Cursor::new(data))
        .context("无法解码音频（格式不支持或文件损坏）")?;
    let duration = decoder.total_duration().unwrap_or(Duration::ZERO);
    // 解码器默认输出 i16，均衡器按 f32 逐帧处理。
    let samples = decoder.convert_samples::<f32>();
    let source = EqSource::new(samples, &eq.gains, eq.preamp_db, eq.enabled);
    Ok((Box::new(source), duration))
}

fn load_source(request: &PlayRequest, eq: &EqSettings) -> Result<LoadedSource> {
    if let Some(data) = read_cache(&request.cache_path, request.ekey.as_deref())? {
        let (source, duration) = build_source(data, eq)?;
        return Ok(LoadedSource {
            source,
            duration,
            from_cache: true,
        });
    }

    let mut errors = Vec::new();
    let mut urls = vec![request.url.clone()];
    urls.extend(request.fallback_urls.iter().cloned());
    for candidate in urls {
        match download_audio(&candidate, &request.cache_path, request.ekey.as_deref()) {
            Ok(data) => {
                let (source, duration) = build_source(data, eq)?;
                return Ok(LoadedSource {
                    source,
                    duration,
                    from_cache: false,
                });
            }
            Err(err) => errors.push(format!("{candidate} => {err:#}")),
        }
    }
    bail!("所有播放地址都失败了：{}", errors.join("; "))
}

fn read_cache(path: &Path, ekey: Option<&str>) -> Result<Option<Vec<u8>>> {
    if !path.is_file() {
        return Ok(None);
    }
    let meta = std::fs::metadata(path)?;
    if meta.len() < 1024 {
        return Ok(None);
    }
    let file = File::open(path)?;
    let mut data = Vec::with_capacity(meta.len() as usize);
    if let Some(ekey) = ekey {
        let cipher = qqmusic_decrypt::QmcCipher::from_ekey(ekey)
            .map_err(|err| anyhow::anyhow!("{err}"))?;
        let mut reader =
            qqmusic_decrypt::DecryptReader::new(BufReader::new(file), cipher, meta.len());
        reader.read_to_end(&mut data)?;
    } else {
        BufReader::new(file).read_to_end(&mut data)?;
    }
    Ok(Some(strip_musicex(data)))
}

fn download_audio(url: &str, cache_path: &Path, ekey: Option<&str>) -> Result<Vec<u8>> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(120))
        .connect_timeout(Duration::from_secs(15))
        .user_agent(
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
             (KHTML, like Gecko) Chrome/131.0 Safari/537.36",
        )
        .build()?;
    let bytes = client
        .get(url)
        .header("Referer", "https://y.qq.com/")
        .send()
        .context("音频下载请求失败")?
        .error_for_status()
        .context("音频下载被拒绝")?
        .bytes()
        .context("读取音频数据失败")?
        .to_vec();
    if bytes.len() < 4096 {
        bail!("音频数据过小（{} 字节）", bytes.len());
    }

    // 缓存原始（加密）字节，解密在读取时进行，便于更换 ekey。
    if let Some(dir) = cache_path.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    if let Ok(mut out) = File::create(cache_path) {
        let _ = out.write_all(&bytes);
    }

    let data = match ekey {
        Some(ekey) => {
            let mut data = bytes;
            let mut cipher = qqmusic_decrypt::QmcCipher::from_ekey(ekey)
                .map_err(|err| anyhow::anyhow!("{err}"))?;
            cipher.decrypt(&mut data, 0);
            strip_musicex(data)
        }
        None => bytes,
    };
    Ok(data)
}

fn strip_musicex(mut data: Vec<u8>) -> Vec<u8> {
    if let Ok(info) = qqmusic_decrypt::parse_musicex(&data) {
        let len = info.audio_len as usize;
        if len <= data.len() {
            data.truncate(len);
        }
    }
    data
}

/// 超出上限时按修改时间删除最旧的缓存文件。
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
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        total += meta.len();
        entries.push((meta.modified().unwrap_or(std::time::UNIX_EPOCH), entry.path(), meta.len()));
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
