//! 상자 글자(┌ │ ├ └)로 그린 표를 줄·칸 글로 나눈다. 한 칸이 여러 줄이면 공백 하나로 잇는다.

/// 표 하나: 줄마다 칸 글 목록.
pub type BoxTable = Vec<Vec<String>>;

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 글 `text` 안의 상자 표를 나온 차례대로 모두 돌려준다. 닫히지 않은 표는 버리지 않고 끝까지 읽은 것으로 낸다.
pub fn extract(text: &str) -> Vec<BoxTable> {
    let mut out = Vec::new();
    let mut cur: Option<BoxTable> = None;
    let mut block: Vec<Vec<String>> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('┌') {
            cur = Some(Vec::new());
            block.clear();
            continue;
        }
        let Some(table) = cur.as_mut() else { continue };
        if line.starts_with('├') || line.starts_with('└') {
            table.extend(merge_block(&block));
            block.clear();
            if line.starts_with('└') {
                if let Some(t) = cur.take() {
                    out.push(t);
                }
            }
            continue;
        }
        if line.starts_with('│') {
            let parts: Vec<&str> = line.split('│').collect();
            if parts.len() >= 3 {
                let cells = parts[1..parts.len() - 1]
                    .iter()
                    .map(|c| collapse(c))
                    .collect();
                block.push(cells);
            }
        }
    }
    if let Some(mut t) = cur.take() {
        t.extend(merge_block(&block));
        out.push(t);
    }
    out
}

/// 한 묶음 안에서 칸이 모두 빈 글줄은 줄 나눔으로 본다(├ 없이 빈 줄로 줄을 나눈 표).
fn merge_block(block: &[Vec<String>]) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut part: Vec<Vec<String>> = Vec::new();
    for line in block {
        if line.iter().all(|c| c.is_empty()) {
            if let Some(r) = merge(&part) {
                rows.push(r);
            }
            part.clear();
        } else {
            part.push(line.clone());
        }
    }
    if let Some(r) = merge(&part) {
        rows.push(r);
    }
    rows
}

/// 한 줄 묶음(├ 사이의 여러 글줄)을 칸마다 이어 한 줄로 만든다.
fn merge(block: &[Vec<String>]) -> Option<Vec<String>> {
    let first = block.first()?;
    let n = first.len();
    let mut cols = vec![String::new(); n];
    for line in block {
        for (k, cell) in line.iter().enumerate().take(n) {
            if cell.is_empty() {
                continue;
            }
            if !cols[k].is_empty() {
                cols[k].push(' ');
            }
            cols[k].push_str(cell);
        }
    }
    Some(cols)
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: &str = "앞 글\n┌──┬──┐\n│과세표준 │세율 │\n├──┼──┤\n│1,400만원 이하 │과세표준의 6퍼센트 │\n├──┼──┤\n│1,400만원 초과 │84만원 + (1,400만원을 │\n│5,000만원 이하 │초과하는 금액의 15퍼센트) │\n└──┴──┘\n뒤 글";

    #[test]
    fn reads_rows_and_joins_lines() {
        let ts = extract(T);
        assert_eq!(ts.len(), 1);
        let t = &ts[0];
        assert_eq!(t.len(), 3);
        assert_eq!(
            t[1],
            vec![
                "1,400만원 이하".to_string(),
                "과세표준의 6퍼센트".to_string()
            ]
        );
        assert_eq!(t[2][0], "1,400만원 초과 5,000만원 이하");
        assert_eq!(t[2][1], "84만원 + (1,400만원을 초과하는 금액의 15퍼센트)");
    }

    #[test]
    fn tolerates_indent_and_no_table() {
        let indented: String = T.lines().map(|l| format!("\t\t{l}\n")).collect();
        assert_eq!(extract(&indented).len(), 1);
        assert!(extract("표 없음").is_empty());
    }

    #[test]
    fn blank_lines_split_rows() {
        let t = "┌─┐\n│과세표준 │세율 │\n├─┤\n│5,000만원 이하 │1,000분의 2 │\n│ │ │\n│1억원 초과 │25만원＋1억원 초과금액의 1,000분의 5 │\n└─┘";
        let ts = extract(t);
        assert_eq!(ts[0].len(), 3);
        assert_eq!(ts[0][2][0], "1억원 초과");
    }

    #[test]
    fn unclosed_table_is_kept() {
        let ts = extract("┌─┐\n│a │b │\n├─┤\n│c │d │");
        assert_eq!(ts.len(), 1);
        assert_eq!(ts[0].len(), 2);
    }
}
