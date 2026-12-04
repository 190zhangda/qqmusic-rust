//! 10 段图示均衡器（RBJ biquad peaking EQ）。
//!
//! 作为 `rodio::Source` 适配器插入解码器与输出之间，逐帧处理。

use rodio::Source;

/// 均衡器参数快照：UI 线程设置，播放线程逐帧应用。
#[derive(Clone, Debug)]
pub struct EqSettings {
    pub enabled: bool,
    pub gains: [f32; 10],
    pub preamp_db: f32,
}

impl Default for EqSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            gains: [0.0; 10],
            preamp_db: -3.0,
        }
    }
}

/// 均衡器中心频率（Hz），与常见播放器一致。
pub const BANDS: [f32; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

#[derive(Clone, Copy, Debug)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    /// RBJ peaking EQ：`gain_db` 为增益，`q` 为带宽。
    fn peaking(frequency: f32, sample_rate: f32, gain_db: f32, q: f32) -> Self {
        if gain_db.abs() < 0.01 || sample_rate <= 0.0 {
            return Self::identity();
        }
        let a = 10f32.powf(gain_db / 40.0);
        let omega = 2.0 * std::f32::consts::PI * frequency / sample_rate;
        let (sin, cos) = omega.sin_cos();
        let alpha = sin / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let output = self.b0 * input + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = output;
        if !output.is_finite() {
            *self = Self::identity();
            return input;
        }
        output
    }
}

/// 单声道的 10 段均衡器串联。
struct ChannelEq {
    filters: [Biquad; 10],
}

impl ChannelEq {
    fn new(sample_rate: f32, gains: &[f32; 10], enabled: bool) -> Self {
        let mut filters = [Biquad::identity(); 10];
        for (index, band) in BANDS.iter().enumerate() {
            filters[index] = if enabled {
                Biquad::peaking(*band, sample_rate, gains[index], 1.0)
            } else {
                Biquad::identity()
            };
        }
        Self { filters }
    }

    #[inline]
    fn process(&mut self, sample: f32) -> f32 {
        let mut value = sample;
        for filter in &mut self.filters {
            value = filter.process(value);
        }
        value.clamp(-1.0, 1.0)
    }
}

/// 把均衡器包装成 `Source`，可直接 `append` 到 rodio 的 Sink。
pub struct EqSource<S> {
    inner: S,
    channels: usize,
    channel_index: usize,
    stage: Vec<ChannelEq>,
    preamp: f32,
}

impl<S> EqSource<S>
where
    S: Source<Item = f32>,
{
    /// `gains` 为各段 dB 增益；`enabled = false` 时透传。
    pub fn new(inner: S, gains: &[f32; 10], preamp_db: f32, enabled: bool) -> Self {
        let sample_rate = inner.sample_rate() as f32;
        let channels = inner.channels() as usize;
        let stage = (0..channels)
            .map(|_| ChannelEq::new(sample_rate, gains, enabled))
            .collect();
        let preamp = if enabled {
            10f32.powf(preamp_db / 20.0)
        } else {
            1.0
        };
        Self {
            inner,
            channels: channels.max(1),
            channel_index: 0,
            stage,
            preamp,
        }
    }
}

impl<S> Iterator for EqSource<S>
where
    S: Source<Item = f32>,
{
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        let sample = self.inner.next()?;
        let channel = self.channel_index % self.channels;
        self.channel_index = self.channel_index.wrapping_add(1);
        let filtered = self.stage[channel].process(sample) * self.preamp;
        Some(filtered.clamp(-1.0, 1.0))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

impl<S> Source for EqSource<S>
where
    S: Source<Item = f32>,
{
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }

    fn channels(&self) -> u16 {
        self.inner.channels()
    }

    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }

    fn total_duration(&self) -> Option<std::time::Duration> {
        self.inner.total_duration()
    }

    fn try_seek(&mut self, position: std::time::Duration) -> Result<(), rodio::source::SeekError> {
        // 重置滤波器状态，避免跳转后残留采样导致爆音。
        for channel in &mut self.stage {
            for filter in &mut channel.filters {
                *filter = Biquad {
                    x1: 0.0,
                    x2: 0.0,
                    y1: 0.0,
                    y2: 0.0,
                    ..*filter
                };
            }
        }
        self.inner.try_seek(position)
    }
}

/// 预设方案。
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EqPreset {
    Flat,
    Pop,
    Rock,
    Jazz,
    Classical,
    Bass,
    Vocal,
    Custom,
}

impl EqPreset {
    pub const ALL: [Self; 8] = [
        Self::Flat,
        Self::Pop,
        Self::Rock,
        Self::Jazz,
        Self::Classical,
        Self::Bass,
        Self::Vocal,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Flat => "平直",
            Self::Pop => "流行",
            Self::Rock => "摇滚",
            Self::Jazz => "爵士",
            Self::Classical => "古典",
            Self::Bass => "低音增强",
            Self::Vocal => "人声",
            Self::Custom => "自定义",
        }
    }

    pub fn gains(self) -> [f32; 10] {
        match self {
            Self::Flat | Self::Custom => [0.0; 10],
            Self::Pop => [1.5, 2.5, 2.0, 0.5, -1.0, -1.0, 0.0, 1.5, 2.5, 2.0],
            Self::Rock => [4.5, 3.5, 1.5, -1.0, -1.5, 0.5, 2.5, 3.5, 4.0, 4.0],
            Self::Jazz => [3.0, 2.0, 1.0, 2.0, -1.5, -1.5, 0.0, 1.0, 2.0, 3.0],
            Self::Classical => [3.5, 3.0, 2.0, 1.5, -0.5, -0.5, 0.0, 1.5, 2.5, 3.5],
            Self::Bass => [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            Self::Vocal => [-2.0, -1.5, 0.0, 2.0, 4.0, 4.5, 3.5, 1.5, 0.0, -1.0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_preset_passes_samples_through() {
        let mut filters = ChannelEq::new(44_100.0, &[0.0; 10], false);
        for _ in 0..128 {
            assert!((filters.process(0.25) - 0.25).abs() < 1e-6);
        }
    }

    #[test]
    fn boosting_a_band_changes_the_signal() {
        let mut filters = ChannelEq::new(44_100.0, &[0.0, 0.0, 0.0, 0.0, 6.0, 0.0, 0.0, 0.0, 0.0, 0.0], true);
        // 用 500Hz 正弦驱动，输出能量应明显大于输入。
        let mut input_energy = 0.0;
        let mut output_energy = 0.0;
        for index in 0..4096 {
            let phase = 2.0 * std::f32::consts::PI * 500.0 * index as f32 / 44_100.0;
            let sample = phase.sin() * 0.2;
            let output = filters.process(sample);
            input_energy += sample * sample;
            output_energy += output * output;
        }
        assert!(output_energy > input_energy * 1.2);
    }

    #[test]
    fn presets_have_ten_bands() {
        for preset in EqPreset::ALL {
            assert_eq!(preset.gains().len(), 10);
        }
    }
}
