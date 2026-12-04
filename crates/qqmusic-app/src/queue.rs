//! 播放队列：顺序 / 单曲循环 / 列表循环 / 随机。

use std::collections::VecDeque;

use qqmusic_api::Track;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepeatMode {
    /// 顺序播放，播完停止。
    #[default]
    Sequential,
    /// 单曲循环。
    One,
    /// 列表循环。
    All,
    /// 随机播放。
    Shuffle,
}

impl RepeatMode {
    #[allow(dead_code)]
    pub const ALL: [Self; 4] = [Self::Sequential, Self::One, Self::All, Self::Shuffle];

    pub fn label(self) -> &'static str {
        match self {
            Self::Sequential => "顺序播放",
            Self::One => "单曲循环",
            Self::All => "列表循环",
            Self::Shuffle => "随机播放",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Sequential => "→",
            Self::One => "①",
            Self::All => "⟲",
            Self::Shuffle => "⤨",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Sequential => Self::All,
            Self::All => Self::One,
            Self::One => Self::Shuffle,
            Self::Shuffle => Self::Sequential,
        }
    }
}

/// 队列来源，用于在 UI 上显示“正在播放：xxx”。
#[derive(Clone, Debug, Default)]
pub struct QueueSource {
    pub title: String,
    /// 队列来源（歌单标题），用于 UI 展示。
    #[allow(dead_code)]
    pub playlist: Option<qqmusic_api::Playlist>,
}

#[derive(Default)]
pub struct PlayQueue {
    tracks: Vec<Track>,
    /// 随机模式下已洗牌的索引顺序。
    order: Vec<usize>,
    cursor: Option<usize>,
    mode: RepeatMode,
    pub source: QueueSource,
}

impl PlayQueue {
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub fn len(&self) -> usize {
        self.tracks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    pub fn mode(&self) -> RepeatMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: RepeatMode) {
        let current = self.cursor;
        self.mode = mode;
        self.rebuild_order();
        // 切换模式后保持当前曲目不变。
        if let Some(index) = current {
            self.cursor = Some(index);
        }
    }

    pub fn cycle_mode(&mut self) {
        self.set_mode(self.mode.next());
    }

    pub fn current_index(&self) -> Option<usize> {
        self.cursor
    }

    pub fn current(&self) -> Option<&Track> {
        self.cursor.and_then(|index| self.tracks.get(index))
    }

    #[allow(dead_code)]
    pub fn position(&self) -> Option<(usize, usize)> {
        self.cursor.map(|index| (index + 1, self.tracks.len()))
    }

    /// 用新列表替换队列并定位到指定曲目。
    pub fn replace(&mut self, tracks: Vec<Track>, start: usize, source: QueueSource) {
        self.tracks = tracks;
        self.source = source;
        self.rebuild_order();
        self.cursor = if self.tracks.is_empty() {
            None
        } else {
            Some(start.min(self.tracks.len() - 1))
        };
    }

    /// 追加到队列末尾（“加入队列”）。
    pub fn append(&mut self, tracks: impl IntoIterator<Item = Track>) {
        for track in tracks {
            if self.tracks.iter().any(|existing| existing.mid == track.mid) {
                continue;
            }
            self.tracks.push(track);
        }
        self.rebuild_order();
    }

    /// 插到当前曲目之后（“下一首播放”）。
    pub fn play_next(&mut self, track: Track) {
        self.tracks.retain(|existing| existing.mid != track.mid);
        let insert_at = self.cursor.map(|index| index + 1).unwrap_or(0);
        let insert_at = insert_at.min(self.tracks.len());
        self.tracks.insert(insert_at, track);
        self.rebuild_order();
        if self.cursor.is_none() {
            self.cursor = Some(0);
        }
    }

    pub fn remove(&mut self, index: usize) {
        if index >= self.tracks.len() {
            return;
        }
        self.tracks.remove(index);
        self.cursor = match self.cursor {
            Some(current) if current > index => Some(current - 1),
            Some(current) if current == index => {
                if self.tracks.is_empty() {
                    None
                } else {
                    Some(current.min(self.tracks.len() - 1))
                }
            }
            other => other,
        };
        self.rebuild_order();
    }

    pub fn clear(&mut self) {
        self.tracks.clear();
        self.order.clear();
        self.cursor = None;
    }

    /// 计算“下一首”要播放的索引；返回 None 表示应当停止。
    pub fn advance(&mut self) -> Option<usize> {
        let index = self.cursor?;
        if self.tracks.is_empty() {
            return None;
        }
        match self.mode {
            RepeatMode::One => Some(index),
            RepeatMode::Shuffle => {
                if self.order.len() <= 1 {
                    return Some(index);
                }
                let position = self
                    .order
                    .iter()
                    .position(|candidate| *candidate == index)
                    .unwrap_or(0);
                let next = self.order[(position + 1) % self.order.len()];
                self.cursor = Some(next);
                Some(next)
            }
            RepeatMode::All => {
                let next = (index + 1) % self.tracks.len();
                self.cursor = Some(next);
                Some(next)
            }
            RepeatMode::Sequential => {
                if index + 1 < self.tracks.len() {
                    self.cursor = Some(index + 1);
                    Some(index + 1)
                } else {
                    None
                }
            }
        }
    }

    /// “上一首”。
    pub fn previous(&mut self) -> Option<usize> {
        let index = self.cursor?;
        if self.tracks.is_empty() {
            return None;
        }
        match self.mode {
            RepeatMode::One => Some(index),
            RepeatMode::Shuffle => {
                if self.order.len() <= 1 {
                    return Some(index);
                }
                let position = self
                    .order
                    .iter()
                    .position(|candidate| *candidate == index)
                    .unwrap_or(0);
                let previous = self.order[(position + self.order.len() - 1) % self.order.len()];
                self.cursor = Some(previous);
                Some(previous)
            }
            _ => {
                let previous = if index == 0 {
                    if self.mode == RepeatMode::All {
                        self.tracks.len() - 1
                    } else {
                        0
                    }
                } else {
                    index - 1
                };
                self.cursor = Some(previous);
                Some(previous)
            }
        }
    }

    pub fn set_cursor(&mut self, index: usize) {
        if index < self.tracks.len() {
            self.cursor = Some(index);
        }
    }

    fn rebuild_order(&mut self) {
        self.order = (0..self.tracks.len()).collect();
        if self.mode == RepeatMode::Shuffle {
            // Fisher–Yates，使用系统随机源，避免引入额外依赖。
            let mut seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos() as u64)
                .unwrap_or(0x9E37_79B9_7F4A_7C15);
            let len = self.order.len();
            for index in (1..len).rev() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let pick = (seed % (index as u64 + 1)) as usize;
                self.order.swap(index, pick);
            }
            // 让当前曲目排在最前面，避免切到随机后立刻跳到别处。
            if let Some(current) = self.cursor {
                if let Some(position) = self.order.iter().position(|item| *item == current) {
                    self.order.rotate_left(position);
                }
            }
        }
    }

    /// 队列中尚未播放的曲目（UI 展示“接下来播放”）。
    #[allow(dead_code)]
    pub fn upcoming(&self) -> VecDeque<(usize, Track)> {
        let Some(current) = self.cursor else {
            return VecDeque::new();
        };
        let sequence: Vec<usize> = if self.mode == RepeatMode::Shuffle {
            self.order
                .iter()
                .copied()
                .skip_while(|index| *index != current)
                .skip(1)
                .collect()
        } else {
            ((current + 1)..self.tracks.len()).collect()
        };
        sequence
            .into_iter()
            .filter_map(|index| self.tracks.get(index).cloned().map(|track| (index, track)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(mid: &str) -> Track {
        Track {
            song_id: None,
            song_type: 0,
            mid: mid.to_owned(),
            media_mid: None,
            standard_size_bytes: None,
            high_size_bytes: None,
            lossless_size_bytes: None,
            hi_res_size_bytes: None,
            atmos_stereo_size_bytes: None,
            atmos_surround_size_bytes: None,
            master_size_bytes: None,
            title: mid.to_owned(),
            artists: String::new(),
            artist_details: Vec::new(),
            album: String::new(),
            album_mid: String::new(),
            cover_url: None,
            duration_seconds: 0,
        }
    }

    fn queue() -> PlayQueue {
        let mut queue = PlayQueue::default();
        queue.replace(
            vec![track("a"), track("b"), track("c")],
            0,
            QueueSource::default(),
        );
        queue
    }

    #[test]
    fn sequential_stops_at_end() {
        let mut queue = queue();
        assert_eq!(queue.advance(), Some(1));
        assert_eq!(queue.advance(), Some(2));
        assert_eq!(queue.advance(), None);
    }

    #[test]
    fn all_mode_wraps_around() {
        let mut queue = queue();
        queue.set_mode(RepeatMode::All);
        queue.set_cursor(2);
        assert_eq!(queue.advance(), Some(0));
    }

    #[test]
    fn one_mode_repeats_current() {
        let mut queue = queue();
        queue.set_mode(RepeatMode::One);
        queue.set_cursor(1);
        assert_eq!(queue.advance(), Some(1));
        assert_eq!(queue.previous(), Some(1));
    }

    #[test]
    fn play_next_inserts_after_current() {
        let mut queue = queue();
        queue.play_next(track("x"));
        assert_eq!(queue.tracks()[1].mid, "x");
        assert_eq!(queue.len(), 4);
    }

    #[test]
    fn append_skips_duplicates() {
        let mut queue = queue();
        queue.append(vec![track("b"), track("d")]);
        assert_eq!(queue.len(), 4);
        assert_eq!(queue.tracks()[3].mid, "d");
    }

    #[test]
    fn removing_before_cursor_shifts_it() {
        let mut queue = queue();
        queue.set_cursor(2);
        queue.remove(0);
        assert_eq!(queue.current().map(|item| item.mid.as_str()), Some("c"));
    }

    #[test]
    fn shuffle_visits_every_track() {
        let mut queue = PlayQueue::default();
        queue.replace(
            (0..20).map(|index| track(&format!("t{index}"))).collect(),
            0,
            QueueSource::default(),
        );
        queue.set_mode(RepeatMode::Shuffle);
        let mut seen = std::collections::HashSet::new();
        seen.insert(0usize);
        for _ in 0..19 {
            let next = queue.advance().expect("shuffle advances");
            seen.insert(next);
        }
        assert_eq!(seen.len(), 20);
    }
}
