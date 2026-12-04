//! 歌词解析：QRC（带逐字时间轴）与 LRC 两种格式 → 统一时间轴行。

#[derive(Clone, Debug, Default)]
pub struct LyricLine {
    /// 行开始时间（毫秒）。
    pub time_ms: u64,
    pub text: String,
    /// 翻译（若有）。
    pub translation: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Lyrics {
    pub lines: Vec<LyricLine>,
    pub has_content: bool,
}

impl Lyrics {
    /// 当前时间对应的行下标。
    ///
    /// 首行开始之前就让首行高亮，避免播放开头时歌词区一片空白。
    pub fn active_line(&self, time_ms: u64) -> Option<usize> {
        if self.lines.is_empty() {
            return None;
        }
        let index = self.lines.partition_point(|line| line.time_ms <= time_ms);
        Some(index.saturating_sub(1))
    }
}

/// 解析歌词原文（自动识别 QRC XML 或 LRC 文本）。
pub fn parse(lyric: &str, translation: Option<&str>) -> Lyrics {
    let translations = translation.map(parse_lrc).unwrap_or_default();
    let mut lyrics = if lyric.contains("LyricContent") || lyric.contains("<QrcInfos") {
        parse_qrc(lyric)
    } else {
        Lyrics {
            lines: parse_lrc(lyric),
            has_content: false,
        }
    };
    if lyrics.lines.is_empty() {
        return Lyrics {
            lines: Vec::new(),
            has_content: false,
        };
    }

    for line in &mut lyrics.lines {
        // 翻译行按同一时间戳对齐。
        if let Some(found) = translations
            .iter()
            .find(|candidate| candidate.time_ms.abs_diff(line.time_ms) <= 50)
        {
            if !found.text.trim().is_empty() {
                line.translation = Some(found.text.clone());
            }
        }
    }
    lyrics.has_content = lyrics.lines.iter().any(|line| !line.text.trim().is_empty());
    lyrics
}

fn parse_qrc(xml: &str) -> Lyrics {
    let content = qrc_content(xml).unwrap_or_default();
    if content.is_empty() {
        return Lyrics::default();
    }
    let mut lines = Vec::new();
    // 形如 [1000,500]字(1000,250)字(1250,250)
    for segment in content.split('/') {
        let segment = segment.trim();
        if segment.is_empty() {
            continue;
        }
        let Some((header, body)) = segment.split_once(']') else {
            continue;
        };
        let start = header
            .trim_start_matches('[')
            .split(',')
            .next()
            .and_then(|value| value.trim().parse::<u64>().ok())
            .unwrap_or_default();
        let text = strip_qrc_marks(body);
        if text.trim().is_empty() {
            lines.push(LyricLine {
                time_ms: start,
                text: String::new(),
                translation: None,
            });
            continue;
        }
        lines.push(LyricLine {
            time_ms: start,
            text,
            translation: None,
        });
    }
    lines.sort_by_key(|line| line.time_ms);
    Lyrics {
        has_content: !lines.is_empty(),
        lines,
    }
}

/// 从 QRC XML 里取出 `LyricContent` 属性值。
fn qrc_content(xml: &str) -> Option<String> {
    let marker = "LyricContent=\"";
    let start = xml.find(marker)? + marker.len();
    let rest = &xml[start..];
    let end = rest.find('"')?;
    Some(rest[..end].replace("&#10;", "\n").replace("&quot;", "\""))
}

/// 去掉 QRC 的逐字时间标记 `(1000,250)`，保留文字。
fn strip_qrc_marks(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '(' {
            // 只吞掉纯数字/逗号组成的时间标记。
            let mut lookahead = chars.clone();
            let mut is_marker = false;
            let mut buf = String::new();
            while let Some(&next) = lookahead.peek() {
                if next.is_ascii_digit() || next == ',' {
                    buf.push(next);
                    lookahead.next();
                } else if next == ')' {
                    lookahead.next();
                    is_marker = true;
                    break;
                } else {
                    break;
                }
            }
            if is_marker && buf.contains(',') {
                chars = lookahead;
                continue;
            }
            out.push(c);
        } else {
            out.push(c);
        }
    }
    out.trim().to_owned()
}

/// 解析标准 LRC：`[mm:ss.xxx]文本`。
fn parse_lrc(text: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        let mut times = Vec::new();
        let mut remainder = raw;
        while let Some(rest) = remainder.strip_prefix('[') {
            let Some((inner, after)) = rest.split_once(']') else {
                break;
            };
            if let Some(time) = parse_lrc_time(inner) {
                times.push(time);
                remainder = after;
            } else {
                break;
            }
        }
        if times.is_empty() {
            continue;
        }
        let text = remainder.trim().to_owned();
        for time in times {
            lines.push(LyricLine {
                time_ms: time,
                text: text.clone(),
                translation: None,
            });
        }
    }
    lines.sort_by_key(|line| line.time_ms);
    lines
}

fn parse_lrc_time(value: &str) -> Option<u64> {
    let (minutes, rest) = value.split_once(':')?;
    let minutes: u64 = minutes.trim().parse().ok()?;
    let (seconds, fraction) = match rest.split_once('.') {
        Some((seconds, fraction)) => (seconds, fraction),
        None => (rest, ""),
    };
    let seconds: u64 = seconds.trim().parse().ok()?;
    let millis = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u64>().ok()? * 100,
        2 => fraction.parse::<u64>().ok()? * 10,
        _ => fraction.get(..3)?.parse::<u64>().ok()?,
    };
    Some(minutes * 60_000 + seconds * 1_000 + millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_lines_with_multiple_timestamps() {
        let lyrics = parse("[00:01.00]第一行\n[00:12.500][00:20.000]重复行", None);
        assert_eq!(lyrics.lines.len(), 3);
        assert_eq!(lyrics.lines[0].time_ms, 1_000);
        assert_eq!(lyrics.lines[1].time_ms, 12_500);
        assert_eq!(lyrics.lines[2].time_ms, 20_000);
        assert_eq!(lyrics.lines[1].text, "重复行");
    }

    #[test]
    fn parses_qrc_with_per_character_marks() {
        let xml = r#"<QrcInfos><LyricInfo><Lyric_1 LyricContent="[1000,500]你好(1000,250)世界(1250,250)"/></LyricInfo></QrcInfos>"#;
        let lyrics = parse(xml, None);
        assert_eq!(lyrics.lines.len(), 1);
        assert_eq!(lyrics.lines[0].time_ms, 1_000);
        assert_eq!(lyrics.lines[0].text, "你好世界");
    }

    #[test]
    fn pairs_translation_by_timestamp() {
        let lyrics = parse("[00:01.00]原文", Some("[00:01.00]translated"));
        assert_eq!(lyrics.lines[0].translation.as_deref(), Some("translated"));
    }

    #[test]
    fn finds_active_line() {
        let lyrics = parse("[00:01.00]a\n[00:05.00]b", None);
        assert_eq!(lyrics.active_line(500), Some(0));
        assert_eq!(lyrics.active_line(6_000), Some(1));
        // 首行开始之前也让首行高亮，避免开头空白。
        assert_eq!(lyrics.active_line(0), Some(0));
    }
}
