//! 协议表里用到的那一小部分正则：^ $ . * ? | 分组、否定前瞻 (?!…)、\d 和 \.，不区分大小写。
//! 表里照抄 Python 版的写法，和 re.search(…, re.I) 的结果一致（对照测试逐条比较）。

/// text 里有没有匹配 pattern 的一段。
pub fn search(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    (0..=text.len()).any(|at| alternatives(&pattern, &text, at, &mut |_| true))
}

/// 顶层按 | 分开，任一支匹配且后续成功即可。
fn alternatives(p: &[char], s: &[char], at: usize, then: &mut dyn FnMut(usize) -> bool) -> bool {
    let (mut depth, mut start, mut i) = (0u32, 0, 0);
    while i < p.len() {
        match p[i] {
            '\\' => i += 1,
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '|' if depth == 0 => {
                if sequence(&p[start..i], s, at, then) {
                    return true;
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    sequence(&p[start..], s, at, then)
}

/// 和开头的 ( 配对的 ) 的位置。
fn closing(p: &[char]) -> usize {
    let (mut depth, mut i) = (0u32, 0);
    while i < p.len() {
        match p[i] {
            '\\' => i += 1,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
        i += 1;
    }
    p.len().saturating_sub(1)
}

fn same(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

fn sequence(p: &[char], s: &[char], at: usize, then: &mut dyn FnMut(usize) -> bool) -> bool {
    let Some(&head) = p.first() else { return then(at) };
    match head {
        '^' => return at == 0 && sequence(&p[1..], s, at, then),
        '$' => {
            let end = at == s.len() || (at + 1 == s.len() && s[at] == '\n');
            return end && sequence(&p[1..], s, at, then);
        }
        _ => {}
    }
    if head == '(' {
        let close = closing(p);
        let (inside, rest) = (&p[1..close], &p[close + 1..]);
        if let ['?', '!', body @ ..] = inside {
            return !alternatives(body, s, at, &mut |_| true) && sequence(rest, s, at, then);
        }
        if rest.first() == Some(&'?') {
            return alternatives(inside, s, at, &mut |next| sequence(&rest[1..], s, next, then))
                || sequence(&rest[1..], s, at, then);
        }
        return alternatives(inside, s, at, &mut |next| sequence(rest, s, next, then));
    }
    let width = if head == '\\' { 2 } else { 1 };
    let matches = |i: usize| {
        s.get(i).is_some_and(|&c| match (head, p.get(1)) {
            ('.', _) => c != '\n',
            ('\\', Some('d')) => c.is_numeric(),
            ('\\', Some(&literal)) => same(c, literal),
            _ => same(c, head),
        })
    };
    let rest = &p[width.min(p.len())..];
    match rest.first() {
        Some('*') => {
            let mut end = at;
            while matches(end) {
                end += 1;
            }
            (at..=end).rev().any(|i| sequence(&rest[1..], s, i, then))
        }
        Some('?') => (matches(at) && sequence(&rest[1..], s, at + 1, then)) || sequence(&rest[1..], s, at, then),
        _ => matches(at) && sequence(rest, s, at + 1, then),
    }
}
