use crate::binding::Binding;

#[derive(Debug, Default)]
pub struct Query {
    pub app: Option<String>,
    pub mode: Option<String>,
    pub terms: Vec<String>,
}

pub fn parse(q: &str) -> Query {
    let mut out = Query::default();
    for word in q.split_whitespace() {
        if let Some(a) = word.strip_prefix("app:") {
            out.app = Some(a.to_lowercase());
        } else if let Some(m) = word.strip_prefix("mode:") {
            out.mode = Some(m.to_string());
        } else {
            out.terms.push(word.to_lowercase());
        }
    }
    out
}

/// Matching bindings, best first. With no free text, the original order is kept.
/// A term that appears verbatim somewhere only matches verbatim; fuzzy matching is the fallback.
pub fn search<'a>(bindings: &'a [Binding], q: &Query) -> Vec<&'a Binding> {
    let pool: Vec<(&Binding, String)> = bindings
        .iter()
        .filter(|b| q.app.as_ref().is_none_or(|a| b.app.to_lowercase().starts_with(a)))
        .filter(|b| q.mode.as_ref().is_none_or(|m| b.mode.as_deref() == Some(m.as_str())))
        .map(|b| (b, haystack(b)))
        .collect();
    let exact: Vec<bool> = q.terms.iter().map(|t| pool.iter().any(|(_, h)| h.contains(t.as_str()))).collect();
    let mut hits: Vec<(i32, &Binding)> = pool
        .iter()
        .filter_map(|(b, hay)| {
            q.terms
                .iter()
                .zip(&exact)
                .map(|(t, &ex)| if ex && !hay.contains(t.as_str()) { None } else { score(hay, t) })
                .sum::<Option<i32>>()
                .map(|s| (s, *b))
        })
        .collect();
    hits.sort_by_key(|(s, _)| -s);
    hits.into_iter().map(|(_, b)| b).collect()
}

fn haystack(b: &Binding) -> String {
    format!("{} {} {} {}", b.keys, b.nickname.as_deref().unwrap_or(""), b.action.as_deref().unwrap_or(""), b.app).to_lowercase()
}

fn score(hay: &str, term: &str) -> Option<i32> {
    if let Some(pos) = hay.find(term) {
        let word_start = pos == 0 || !hay.as_bytes()[pos - 1].is_ascii_alphanumeric();
        return Some(1000 - pos.min(500) as i32 + if word_start { 200 } else { 0 });
    }
    let hay: Vec<char> = hay.chars().collect();
    let term: Vec<char> = term.chars().collect();
    let best = (0..hay.len())
        .filter(|&s| hay[s] == term[0])
        .filter_map(|start| {
            let mut at = start;
            let mut gaps = 0;
            for &t in &term[1..] {
                let next = (at + 1..hay.len()).find(|&i| hay[i] == t)?;
                gaps += next - at - 1;
                at = next;
            }
            Some(gaps)
        })
        .min()?;
    (best <= 2 * term.len()).then(|| 100 - best as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binding::Origin;

    fn b(app: &str, keys: &str, action: &str, nick: Option<&str>) -> Binding {
        Binding {
            app: app.into(),
            keys: keys.parse().unwrap(),
            action: Some(action.into()),
            mode: None,
            nickname: nick.map(Into::into),
            origin: Origin::Get,
        }
    }

    #[test]
    fn filters_and_ranks() {
        let all = vec![
            b("kitty", "ctrl+c", "copy_or_interrupt", None),
            b("kitty", "ctrl+v", "paste", Some("Paste clipboard")),
            b("rift", "alt+c", "center_window", None),
        ];
        let names = |q: &str| search(&all, &parse(q)).iter().map(|b| b.keys.to_string()).collect::<Vec<_>>();
        assert_eq!(names("copy"), vec!["ctrl+c"]);
        assert_eq!(names("app:rift"), vec!["alt+c"]);
        assert_eq!(names("clipboard"), vec!["ctrl+v"]);
        assert_eq!(names("cpy"), vec!["ctrl+c"], "subsequence match");
        assert_eq!(names("app:kitty paste"), vec!["ctrl+v"]);
        assert_eq!(names("zzz"), Vec::<String>::new());
        assert_eq!(names("ctrl+c"), vec!["ctrl+c"], "verbatim hits suppress fuzzy ones");
    }
}
