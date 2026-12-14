//! 한국 법령 글의 금액(「1억7,406만원」「3억2천5백만원」「60,000원」)과 세율(「6퍼센트」「100분의 15」
//! 「1천분의 2.5」「1,000분의 1.5」) 읽기. 읽지 못하면 `None`을 돌려주고, 추측하지 않는다.

/// 소수점 자리를 정수로 바꾼 값: (정수, 10의 거듭제곱 지수). 「2.5」 → (25, 1).
fn parse_decimal(s: &str) -> Option<(u128, u32)> {
    if s.is_empty() {
        return None;
    }
    let mut int: u128 = 0;
    let mut frac_digits: u32 = 0;
    let mut seen_dot = false;
    let mut seen_digit = false;
    for c in s.chars() {
        match c {
            '0'..='9' => {
                int = int
                    .checked_mul(10)?
                    .checked_add(u128::from(c as u8 - b'0'))?;
                if seen_dot {
                    frac_digits += 1;
                }
                seen_digit = true;
            }
            '.' if !seen_dot => seen_dot = true,
            ',' if !seen_dot => {}
            _ => return None,
        }
    }
    if !seen_digit {
        return None;
    }
    Some((int, frac_digits))
}

/// 만 아래 묶음(「1천800」「2천5백」「7,406」「천」)을 읽는다. 소수는 받지 않는다.
fn parse_small(s: &str) -> Option<u128> {
    if s.is_empty() {
        return None;
    }
    let mut total: u128 = 0;
    let mut digits = String::new();
    for c in s.chars() {
        match c {
            '0'..='9' | ',' => digits.push(c),
            '천' | '백' | '십' => {
                let mult: u128 = match c {
                    '천' => 1000,
                    '백' => 100,
                    _ => 10,
                };
                let n = if digits.is_empty() {
                    1
                } else {
                    parse_int(&digits)?
                };
                total = total.checked_add(n.checked_mul(mult)?)?;
                digits.clear();
            }
            _ => return None,
        }
    }
    if !digits.is_empty() {
        total = total.checked_add(parse_int(&digits)?)?;
    }
    Some(total)
}

fn parse_int(s: &str) -> Option<u128> {
    let (v, frac) = parse_decimal(s)?;
    if frac != 0 {
        return None;
    }
    Some(v)
}

/// 「…원」으로 끝나는 금액을 원 단위 정수로 읽는다. 큰 단위는 조·억·만, 작은 단위는 천·백·십.
pub fn parse_money(raw: &str) -> Option<u128> {
    let s: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    let s = s.strip_suffix('원')?;
    if s.is_empty() {
        return None;
    }
    let mut total: u128 = 0;
    let mut group = String::new();
    for c in s.chars() {
        let unit: Option<u128> = match c {
            '조' => Some(1_000_000_000_000),
            '억' => Some(100_000_000),
            '만' => Some(10_000),
            _ => None,
        };
        match unit {
            Some(u) => {
                let n = if group.is_empty() {
                    1
                } else {
                    parse_small(&group)?
                };
                total = total.checked_add(n.checked_mul(u)?)?;
                group.clear();
            }
            None => group.push(c),
        }
    }
    if !group.is_empty() {
        total = total.checked_add(parse_small(&group)?)?;
    }
    Some(total)
}

/// 세율 (분자, 분모). 「15퍼센트」 → (15, 100), 「1천분의 2.5」 → (25, 10000).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Ratio {
    pub num: u128,
    pub den: u128,
}

fn pow10(e: u32) -> Option<u128> {
    10u128.checked_pow(e)
}

/// 글 `s` 안에서 마지막으로 나오는 세율 표현을 읽는다. 없으면 `None`.
pub fn parse_last_rate(s: &str) -> Option<Ratio> {
    let chars: Vec<char> = s.chars().collect();
    let mut best: Option<(usize, Ratio)> = None;
    // 「N분의 M」
    let mut i = 0;
    while i + 1 < chars.len() {
        if chars[i] == '분' && chars[i + 1] == '의' {
            // 「100 분의 3」처럼 수와 「분의」 사이에 띄어쓰기가 있는 옛 글도 읽는다.
            let mut end = i;
            while end > 0 && chars[end - 1] == ' ' {
                end -= 1;
            }
            let mut b = end;
            while b > 0 && is_num_char(chars[b - 1]) {
                b -= 1;
            }
            let den_txt: String = chars[b..end].iter().collect();
            let mut a = i + 2;
            while a < chars.len() && chars[a] == ' ' {
                a += 1;
            }
            let mut e = a;
            while e < chars.len() && (chars[e].is_ascii_digit() || chars[e] == '.') {
                e += 1;
            }
            let num_txt: String = chars[a..e].iter().collect();
            if let (Some(den_base), Some((num, frac))) =
                (parse_den(&den_txt), parse_decimal(&num_txt))
            {
                if let Some(scale) = pow10(frac) {
                    if let Some(den) = den_base.checked_mul(scale) {
                        best = Some((i, Ratio { num, den }));
                    }
                }
            }
        }
        i += 1;
    }
    // 「M퍼센트」·「M%」
    for (pos, w) in [("퍼센트", 3usize), ("%", 1usize)] {
        let pat: Vec<char> = pos.chars().collect();
        let mut j = 0;
        while j + w <= chars.len() {
            if chars[j..j + w] == pat[..] {
                // 「퍼센트포인트」는 세율이 아니라 차이이므로 건너뛴다.
                let tail: String = chars[j + w..].iter().take(3).collect();
                if !tail.starts_with("포인트") {
                    let mut b = j;
                    while b > 0 && (chars[b - 1].is_ascii_digit() || chars[b - 1] == '.') {
                        b -= 1;
                    }
                    let num_txt: String = chars[b..j].iter().collect();
                    if let Some((num, frac)) = parse_decimal(&num_txt) {
                        if let Some(scale) = pow10(frac) {
                            if let Some(den) = 100u128.checked_mul(scale) {
                                if best.is_none_or(|(p, _)| j > p) {
                                    best = Some((j, Ratio { num, den }));
                                }
                            }
                        }
                    }
                }
            }
            j += 1;
        }
    }
    best.map(|(_, r)| r)
}

fn is_num_char(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, ',' | '천' | '만' | '백' | '십')
}

/// 「100」「1천」「1,000」「1만」「10만」 같은 분모.
fn parse_den(s: &str) -> Option<u128> {
    if s.is_empty() {
        return None;
    }
    if let Some(head) = s.strip_suffix('만') {
        let n = if head.is_empty() {
            1
        } else {
            parse_small(head)?
        };
        return n.checked_mul(10_000);
    }
    parse_small(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_forms() {
        assert_eq!(parse_money("1,400만원"), Some(14_000_000));
        assert_eq!(parse_money("84만원"), Some(840_000));
        assert_eq!(parse_money("1억5천만원"), Some(150_000_000));
        assert_eq!(parse_money("1억7,406만원"), Some(174_060_000));
        assert_eq!(parse_money("3억8,406만원"), Some(384_060_000));
        assert_eq!(parse_money("3억2천5백만원"), Some(325_000_000));
        assert_eq!(parse_money("1천800만원"), Some(18_000_000));
        assert_eq!(parse_money("60,000원"), Some(60_000));
        assert_eq!(parse_money("10억원"), Some(1_000_000_000));
        assert_eq!(parse_money(" 5,000만원 "), Some(50_000_000));
    }

    #[test]
    fn money_rejects() {
        assert_eq!(parse_money("10퍼센트"), None);
        assert_eq!(parse_money("원"), None);
        assert_eq!(parse_money(""), None);
        assert_eq!(parse_money("만 65세"), None);
        assert_eq!(parse_money("1.5억원"), None);
        assert_eq!(parse_money("일천만원"), None);
    }

    #[test]
    fn rate_forms() {
        assert_eq!(
            parse_last_rate("과세표준의 6퍼센트"),
            Some(Ratio { num: 6, den: 100 })
        );
        assert_eq!(
            parse_last_rate("84만원 + (1,400만원을 초과하는 금액의 15퍼센트)"),
            Some(Ratio { num: 15, den: 100 })
        );
        assert_eq!(
            parse_last_rate("과세표준의 100분의 9"),
            Some(Ratio { num: 9, den: 100 })
        );
        assert_eq!(
            parse_last_rate("1천분의 2.5"),
            Some(Ratio {
                num: 25,
                den: 10_000
            })
        );
        assert_eq!(
            parse_last_rate("60,000원＋6천만원 초과금액의 1,000분의 1.5"),
            Some(Ratio {
                num: 15,
                den: 10_000
            })
        );
        assert_eq!(
            parse_last_rate("1만분의 30"),
            Some(Ratio {
                num: 30,
                den: 10_000
            })
        );
        assert_eq!(
            parse_last_rate("1천만원 + 2억원을 초과하는 금액의 100 분의 3"),
            Some(Ratio { num: 3, den: 100 })
        );
    }

    #[test]
    fn rate_rejects() {
        assert_eq!(parse_last_rate("25만원"), None);
        assert_eq!(parse_last_rate("하락률 － 10퍼센트포인트"), None);
        assert_eq!(parse_last_rate(""), None);
    }
}
