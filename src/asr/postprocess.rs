pub fn clean_single_line(text: &str) -> String {
    let without_breaks: String = text
        .chars()
        .filter(|ch| *ch != '\n' && *ch != '\r')
        .collect();
    let trimmed = without_breaks.trim();
    if trimmed.is_empty() {
        String::new()
    } else {
        trimmed.to_string()
    }
}

pub fn process_text(text: &str, smart_spacing: bool, voice_commands: bool, rules: &str) -> String {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut current = apply_rules(&normalized, rules);
    if voice_commands {
        current = apply_voice_commands(&current);
    }
    if smart_spacing {
        current = cleanup_lines(&current);
    }
    current.trim().to_string()
}

fn parse_rules(rules: &str) -> Vec<(Vec<char>, String)> {
    let mut parsed: Vec<(Vec<char>, String)> = Vec::new();
    for item in rules.split([';', '\n']) {
        let Some((left, right)) = item.split_once('=') else {
            continue;
        };
        let from = left.trim();
        let to = right.trim();
        if from.is_empty() {
            continue;
        }
        let lower: Vec<char> = from.chars().flat_map(char::to_lowercase).collect();
        if !lower.is_empty() {
            parsed.push((lower, to.to_string()));
        }
    }
    parsed.sort_by_key(|(chars, _)| std::cmp::Reverse(chars.len()));
    parsed
}

fn match_lower_at(text: &str, from_lower: &[char]) -> Option<usize> {
    let mut end_byte = 0usize;
    let mut chars = text.chars();
    for expected in from_lower {
        let ch = chars.next()?;
        let mut lowered = ch.to_lowercase();
        if lowered.next()? != *expected {
            return None;
        }
        end_byte += ch.len_utf8();
    }
    Some(end_byte)
}

fn apply_rules(text: &str, rules: &str) -> String {
    let parsed = parse_rules(rules);
    if parsed.is_empty() || text.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while !rest.is_empty() {
        let mut matched: Option<(usize, &str)> = None;
        for (from_lower, to) in &parsed {
            if let Some(len) = match_lower_at(rest, from_lower) {
                matched = Some((len, to.as_str()));
                break;
            }
        }
        if let Some((len, to)) = matched {
            out.push_str(to);
            rest = &rest[len..];
        } else if let Some(ch) = rest.chars().next() {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        } else {
            break;
        }
    }
    out
}

fn apply_voice_commands(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out: Vec<String> = Vec::with_capacity(words.len());
    let mut index = 0usize;
    while index < words.len() {
        let w0 = words[index]
            .trim_matches(|ch: char| ch == ',' || ch == '.')
            .to_lowercase();
        let w1 = words
            .get(index + 1)
            .map(|w| {
                w.trim_matches(|ch: char| ch == ',' || ch == '.')
                    .to_lowercase()
            })
            .unwrap_or_default();
        let pair = (w0.as_str(), w1.as_str());
        let two_token: Option<&str> = match pair {
            ("новая", "строка") => Some("\n"),
            ("новый", "абзац") => Some("\n\n"),
            ("вопросительный", "знак") => Some("?"),
            ("восклицательный", "знак") => Some("!"),
            ("точка", "с")
                if index + 2 < words.len()
                    && words[index + 2].to_lowercase().starts_with("запят") =>
            {
                out.push(";".to_string());
                index += 3;
                continue;
            }
            _ => None,
        };
        if let Some(replacement) = two_token {
            out.push(replacement.to_string());
            index += 2;
            continue;
        }
        let one_token: Option<&str> = match w0.as_str() {
            "запятая" => Some(","),
            "точка" => Some("."),
            "двоеточие" => Some(":"),
            _ => None,
        };
        if let Some(replacement) = one_token {
            out.push(replacement.to_string());
        } else {
            out.push(words[index].to_string());
        }
        index += 1;
    }
    out.join(" ")
        .replace(" \n\n ", "\n\n")
        .replace(" \n ", "\n")
}

fn is_space_before_bad(ch: char) -> bool {
    matches!(ch, ',' | '.' | '!' | '?' | ':' | ';' | ')' | '»')
}

fn cleanup_lines(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for raw_line in text.split('\n') {
        let chars: Vec<char> = raw_line
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .collect();
        let mut out = String::with_capacity(raw_line.len());
        for (idx, &ch) in chars.iter().enumerate() {
            let next = chars.get(idx + 1).copied();
            if ch == ' ' {
                if let Some(n) = next {
                    if is_space_before_bad(n) || n == '(' || n == '\n' {
                        continue;
                    }
                }
            }
            if is_space_before_bad(ch) || ch == '(' || ch == '«' {
                while out.ends_with(' ') {
                    out.pop();
                }
            }
            out.push(ch);
            if matches!(ch, ',' | ';' | ':' | '!') {
                if let Some(n) = next {
                    if n != ' ' && n != '\n' && !is_space_before_bad(n) && n != ')' {
                        out.push(' ');
                    }
                }
            }
        }
        let trimmed = out.trim().to_string();
        lines.push(capitalize_sentences(&trimmed));
    }
    lines.join("\n")
}

fn capitalize_sentences(line: &str) -> String {
    let mut result = String::with_capacity(line.len());
    let mut capitalize_next = true;
    for ch in line.chars() {
        if capitalize_next && ch.is_alphabetic() {
            for upper in ch.to_uppercase() {
                result.push(upper);
            }
            capitalize_next = false;
            continue;
        }
        if ch != ' ' {
            capitalize_next = false;
        }
        if matches!(ch, '.' | '!' | '?') {
            capitalize_next = true;
        }
        result.push(ch);
    }
    result
}
