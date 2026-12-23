use serde_json::Value;

// Compose applies --tail to each service. Page the combined stream from its end.
pub(super) fn log_page(output: &str, offset: u16) -> Value {
    let mut lines = output.lines().rev();
    let boundary = offset
        .checked_sub(1)
        .and_then(|index| lines.nth(usize::from(index)));
    let mut page = lines.by_ref().take(100).collect::<Vec<_>>();
    page.reverse();
    let bounded = |line: &str| {
        let prefix = "[ws 00:00:00.000Z] ".len();
        let stamped =
            line.starts_with("[ws ") && line.get(..prefix).is_some_and(|s| s.ends_with("Z] "));
        line.chars()
            .take(if stamped { 4096 + prefix } else { 4096 })
            .collect::<String>()
    };
    let mut text = String::new();
    for line in page {
        text.push_str(&bounded(line));
        text.push('\n');
    }
    serde_json::json!({"output":text,"has_more":offset<=u16::MAX-100 && lines.next().is_some(),"boundary":boundary.map(bounded)})
}

#[cfg(test)]
mod log_tests {
    use super::log_page;
    #[test]
    fn pages_from_end_without_repeating_boundary() {
        let text = (1..=253).map(|n| format!("{n}\n")).collect::<String>();
        for (offset, start, end, more) in [
            (0, 154, 253, true),
            (100, 54, 153, true),
            (200, 1, 53, false),
        ] {
            let page = log_page(&text, offset);
            let expected = (start..=end).map(|n| format!("{n}\n")).collect::<String>();
            assert_eq!(page["output"], expected);
            assert_eq!(page["has_more"], more);
            if offset != 0 {
                assert_eq!(page["boundary"], (end + 1).to_string());
            }
        }
        assert_eq!(log_page("", 0)["has_more"], false);
    }
}
