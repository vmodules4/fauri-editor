//! A flat JSON object of strings, read in its own order (the file's order is the table's).

/// Line, key and the string (or why the value is not one) of each member.
pub(crate) type Members = Vec<(usize, String, Result<String, String>)>;

pub(crate) fn flat(text: &str) -> Result<Members, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    let line = |at: usize| chars[..at.min(chars.len())].iter().filter(|c| **c == '\n').count() + 1;
    let skip = |at: &mut usize| while chars.get(*at).is_some_and(|c| c.is_whitespace()) { *at += 1 };
    skip(&mut at);
    if chars.get(at) != Some(&'{') {
        return Err("line 1: not a JSON object".to_owned());
    }
    at += 1;
    let mut members = Vec::new();
    loop {
        skip(&mut at);
        match chars.get(at) {
            Some('}') => return Ok(members),
            Some(',') => at += 1,
            Some('"') => {
                let start = line(at);
                let key = string(&chars, &mut at).map_err(|why| format!("line {start}: {why}"))?;
                skip(&mut at);
                if chars.get(at) != Some(&':') {
                    return Err(format!("line {}: ':' expected", line(at)));
                }
                at += 1;
                skip(&mut at);
                let value = match chars.get(at) {
                    Some('"') => Ok(string(&chars, &mut at).map_err(|why| format!("line {start}: {why}"))?),
                    _ => {
                        // Not a string: skipped up to the next member.
                        let mut depth = 0i32;
                        while let Some(c) = chars.get(at) {
                            match c {
                                '{' | '[' => depth += 1,
                                '}' | ']' if depth == 0 => break,
                                '}' | ']' => depth -= 1,
                                ',' if depth == 0 => break,
                                '"' => {
                                    string(&chars, &mut at)?;
                                    continue;
                                }
                                _ => {}
                            }
                            at += 1;
                        }
                        Err("the value is not a string".to_owned())
                    }
                };
                members.push((start, key, value));
            }
            _ => return Err(format!("line {}: a key or '}}' expected", line(at))),
        }
    }
}

fn string(chars: &[char], at: &mut usize) -> Result<String, String> {
    *at += 1;
    let mut out = String::new();
    while let Some(&c) = chars.get(*at) {
        *at += 1;
        match c {
            '"' => return Ok(out),
            '\\' => {
                let escaped = chars.get(*at).copied().ok_or("an escape is cut")?;
                *at += 1;
                match escaped {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    'u' => {
                        let unit = |at: &mut usize| -> Result<u32, String> {
                            let hex: String = chars.get(*at..*at + 4).ok_or("an escape is cut")?.iter().collect();
                            *at += 4;
                            u32::from_str_radix(&hex, 16).map_err(|_| format!("\\u{hex} is not hex"))
                        };
                        let first = unit(at)?;
                        let code = if (0xD800..0xDC00).contains(&first) && chars.get(*at) == Some(&'\\') && chars.get(*at + 1) == Some(&'u') {
                            *at += 2;
                            0x10000 + ((first - 0xD800) << 10) + (unit(at)? - 0xDC00)
                        } else {
                            first
                        };
                        out.push(char::from_u32(code).ok_or("a broken \\u escape")?);
                    }
                    other => out.push(other),
                }
            }
            c => out.push(c),
        }
    }
    Err("a string is never closed".to_owned())
}
