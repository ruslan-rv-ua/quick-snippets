// Fuzzy search

use crate::keyboard_layouts::LayoutConverter;
use std::cmp::Reverse;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SearchResult {
    pub id: i64,
    pub title: String,
    pub score: i32,
    pub matched_positions: Vec<usize>,
    pub is_encrypted: bool,
}

/// Sequential character search: returns (score, positions) or None.
/// Score = number_of_matched_chars * 10 (simple, deterministic for fallback penalty).
pub fn fuzzy_match_single_term(term: &str, title_lower: &str) -> Option<(i32, Vec<usize>)> {
    let term: Vec<char> = term.chars().collect();
    let title: Vec<char> = title_lower.chars().collect();
    match_term(&term, &title)
}

/// Fuzzy match a query against a title.
/// Multi-word queries use AND logic; single-word falls back to split search.
pub fn fuzzy_match(query: &str, title: &str) -> Option<(i32, Vec<usize>)> {
    let terms = terms_of(&query.to_lowercase());
    let title: Vec<char> = title.to_lowercase().chars().collect();
    match_query(&terms, &title)
}

/// Search snippets by query. Empty/whitespace query returns all in input order.
///
/// First come the snippets that the query finds as typed, highest score first: exactly the
/// results the search gave before TASK-55, in the same order. After them come the snippets it
/// finds only when a word of the query is read as typed on the same keys in another layout of
/// `layouts`, for example "іуфкср", typed with the Ukrainian layout on the keys of "search";
/// they are also sorted by score. So a query typed in the right layout keeps its results on
/// top, and a query typed in the wrong one still finds its snippets.
pub fn search(
    query: &str,
    snippets: &[(i64, String, bool)],
    layouts: &LayoutConverter,
) -> Vec<SearchResult> {
    if query.trim().is_empty() {
        return snippets
            .iter()
            .map(|(id, title, is_encrypted)| SearchResult {
                id: *id,
                title: title.clone(),
                score: 0,
                matched_positions: vec![],
                is_encrypted: *is_encrypted,
            })
            .collect();
    }

    let terms = terms_of(&query.to_lowercase());
    let alternatives: Vec<Vec<Vec<char>>> = terms
        .iter()
        .map(|term| alternatives_of(term, layouts))
        .collect();
    let convertible = alternatives.iter().any(|a| !a.is_empty());

    let mut as_typed = Vec::new();
    let mut converted = Vec::new();
    for (id, title, is_encrypted) in snippets {
        let title_lower: Vec<char> = title.to_lowercase().chars().collect();
        let (list, (score, positions)) = match match_query(&terms, &title_lower) {
            Some(found) => (&mut as_typed, found),
            None if convertible => match match_converted(&terms, &alternatives, &title_lower) {
                Some(found) => (&mut converted, found),
                None => continue,
            },
            None => continue,
        };
        list.push(SearchResult {
            id: *id,
            title: title.clone(),
            score,
            matched_positions: positions,
            is_encrypted: *is_encrypted,
        });
    }

    // Stable sorts: equal scores keep the order of `snippets`.
    as_typed.sort_by_key(|r| Reverse(r.score));
    converted.sort_by_key(|r| Reverse(r.score));
    as_typed.extend(converted);
    as_typed
}

/// The words of a lowercase query, as characters.
fn terms_of(query_lower: &str) -> Vec<Vec<char>> {
    query_lower
        .split_whitespace()
        .map(|term| term.chars().collect())
        .collect()
}

/// The query (its words, lowercase) found in a title (lowercase). A query of several words
/// needs every word, each found by `match_term`, and scores the sum. A query of one word is
/// found by `match_word`, which may also find it in two parts.
fn match_query(terms: &[Vec<char>], title: &[char]) -> Option<(i32, Vec<usize>)> {
    match terms {
        [] => None,
        [word] => match_word(word, title),
        _ => {
            let mut score = 0;
            let mut positions = Vec::new();
            for term in terms {
                let (term_score, term_positions) = match_term(term, title)?;
                score += term_score;
                positions.extend(term_positions);
            }
            Some((score, positions))
        }
    }
}

/// `term` found in `title` in order, each character at its first place after the one before:
/// its positions in `title` and 10 points for each character.
fn match_term(term: &[char], title: &[char]) -> Option<(i32, Vec<usize>)> {
    if found_from_start(term, title) < term.len() {
        return None;
    }
    let mut positions = Vec::with_capacity(term.len());
    let mut from = 0;
    for &c in term {
        let at = from + title[from..].iter().position(|&t| t == c)?;
        positions.push(at);
        from = at + 1;
    }
    Some((positions.len() as i32 * 10, positions))
}

/// A query of one word: the word found whole (`match_term`), or else in two parts, each found
/// by `match_term` on its own, for 10 points less: "proprd" finds "prd add-req prompt" as
/// "pro" and "prd". Of the places to split the word, the first one that works counts.
fn match_word(word: &[char], title: &[char]) -> Option<(i32, Vec<usize>)> {
    let from_start = found_from_start(word, title);
    if from_start == word.len() {
        return match_term(word, title);
    }
    // Not found whole, so not from the end either: from_end < len, and `at` is at least 1.
    // A split before character `at` works when the first part is found (at <= from_start)
    // and the second part is found (len - at <= from_end): the first split that works is the
    // smallest such `at`, if it leaves a character for the second part. This finds what
    // trying every split in turn finds, without searching the title for each one.
    let from_end = found_from_end(word, title);
    let at = word.len() - from_end;
    if at > from_start || at >= word.len() {
        return None;
    }
    let (first_score, mut positions) = match_term(&word[..at], title)?;
    let (second_score, second_positions) = match_term(&word[at..], title)?;
    positions.extend(second_positions);
    Some((first_score + second_score - 10, positions))
}

/// How many characters of `term`, from its start, `title` holds in that order: the length of
/// the longest start of `term` that `match_term` finds. Taking each character at its first
/// place, as `match_term` does, leaves the most room for the rest, so it finds the longest.
fn found_from_start(term: &[char], title: &[char]) -> usize {
    let mut found = 0;
    for &c in title {
        if found == term.len() {
            break;
        }
        if c == term[found] {
            found += 1;
        }
    }
    found
}

/// The same from the other side: the length of the longest end of `term` that `title` holds
/// in that order.
fn found_from_end(term: &[char], title: &[char]) -> usize {
    let mut found = 0;
    for &c in title.iter().rev() {
        if found == term.len() {
            break;
        }
        if c == term[term.len() - 1 - found] {
            found += 1;
        }
    }
    found
}

/// A word of the query as typed on the same keys in the other layouts, lowercase like the
/// query: each different one once, never the word itself.
fn alternatives_of(term: &[char], layouts: &LayoutConverter) -> Vec<Vec<char>> {
    let word: String = term.iter().collect();
    let mut alternatives: Vec<Vec<char>> = Vec::new();
    for variant in layouts.variants(&word) {
        let chars: Vec<char> = variant.to_lowercase().chars().collect();
        if chars != term && !alternatives.contains(&chars) {
            alternatives.push(chars);
        }
    }
    alternatives
}

/// The query found once its words may be read as typed in another layout, for a title that
/// `match_query` did not find. A query of one word: the best score of its `alternatives`, each
/// found as `match_word` finds it (found whole before found in two parts). A query of several
/// words: each word as typed or as one of its alternatives, the first that `match_term` finds,
/// so words typed in different layouts are found too ("адр лншм" finds "Адреса Kyiv").
fn match_converted(
    terms: &[Vec<char>],
    alternatives: &[Vec<Vec<char>>],
    title: &[char],
) -> Option<(i32, Vec<usize>)> {
    if terms.len() == 1 {
        let mut best: Option<(i32, Vec<usize>)> = None;
        for alternative in &alternatives[0] {
            if let Some(found) = match_word(alternative, title) {
                if best.as_ref().is_none_or(|(score, _)| found.0 > *score) {
                    best = Some(found);
                }
            }
        }
        return best;
    }
    let mut score = 0;
    let mut positions = Vec::new();
    for (term, term_alternatives) in terms.iter().zip(alternatives) {
        let (term_score, term_positions) = std::iter::once(term)
            .chain(term_alternatives)
            .find_map(|t| match_term(t, title))?;
        score += term_score;
        positions.extend(term_positions);
    }
    Some((score, positions))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keyboard_layouts::test_tables::{de, en_us, uk};

    fn snippets(items: &[(i64, &str, bool)]) -> Vec<(i64, String, bool)> {
        items
            .iter()
            .map(|(id, t, e)| (*id, t.to_string(), *e))
            .collect()
    }

    /// No other layout: the search as it was before TASK-55.
    fn no_layouts() -> LayoutConverter {
        LayoutConverter::default()
    }

    /// English (United States), Ukrainian (Enhanced) and German installed.
    fn en_uk_de() -> LayoutConverter {
        LayoutConverter::new(&[en_us(), uk(), de()])
    }

    fn ids(results: &[SearchResult]) -> Vec<i64> {
        results.iter().map(|r| r.id).collect()
    }

    /// The search as it was before TASK-55, word for word, to check that the search still
    /// finds and orders everything the same way.
    mod before {
        use super::super::SearchResult;

        pub fn fuzzy_match_single_term(term: &str, title_lower: &str) -> Option<(i32, Vec<usize>)> {
            let title_chars: Vec<char> = title_lower.chars().collect();
            let mut positions = Vec::new();
            let mut ti = 0;

            for tc in term.chars() {
                let mut found = false;
                while ti < title_chars.len() {
                    if title_chars[ti] == tc {
                        positions.push(ti);
                        ti += 1;
                        found = true;
                        break;
                    }
                    ti += 1;
                }
                if !found {
                    return None;
                }
            }

            let score = (positions.len() as i32) * 10;
            Some((score, positions))
        }

        pub fn fuzzy_match(query: &str, title: &str) -> Option<(i32, Vec<usize>)> {
            let query_lower = query.to_lowercase();
            let title_lower = title.to_lowercase();

            let terms: Vec<&str> = query_lower.split_whitespace().collect();

            if terms.is_empty() {
                return None;
            }

            if terms.len() > 1 {
                let mut total_score = 0i32;
                let mut all_positions = Vec::new();
                for term in &terms {
                    match fuzzy_match_single_term(term, &title_lower) {
                        Some((score, positions)) => {
                            total_score += score;
                            all_positions.extend(positions);
                        }
                        None => return None,
                    }
                }
                return Some((total_score, all_positions));
            }

            let term = terms[0];

            if let Some((score, positions)) = fuzzy_match_single_term(term, &title_lower) {
                return Some((score, positions));
            }

            let term_chars: Vec<char> = term.chars().collect();
            let len = term_chars.len();

            for i in 1..len {
                let left: String = term_chars[..i].iter().collect();
                let right: String = term_chars[i..].iter().collect();

                if let Some((ls, mut lp)) = fuzzy_match_single_term(&left, &title_lower) {
                    if let Some((rs, rp)) = fuzzy_match_single_term(&right, &title_lower) {
                        let base_score = ls + rs;
                        lp.extend(rp);
                        return Some((base_score - 10, lp));
                    }
                }
            }

            None
        }

        pub fn search(query: &str, snippets: &[(i64, String, bool)]) -> Vec<SearchResult> {
            if query.trim().is_empty() {
                return snippets
                    .iter()
                    .map(|(id, title, is_encrypted)| SearchResult {
                        id: *id,
                        title: title.clone(),
                        score: 0,
                        matched_positions: vec![],
                        is_encrypted: *is_encrypted,
                    })
                    .collect();
            }

            let mut results: Vec<SearchResult> = snippets
                .iter()
                .filter_map(|(id, title, is_encrypted)| {
                    fuzzy_match(query, title).map(|(score, positions)| SearchResult {
                        id: *id,
                        title: title.clone(),
                        score,
                        matched_positions: positions,
                        is_encrypted: *is_encrypted,
                    })
                })
                .collect();

            results.sort_by_key(|a| std::cmp::Reverse(a.score));
            results
        }
    }

    /// Every string of `alphabet` from 1 to `max_len` characters long.
    fn all_strings(alphabet: &[char], max_len: usize) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        let mut last: Vec<String> = vec![String::new()];
        for _ in 0..max_len {
            last = last
                .iter()
                .flat_map(|s| alphabet.iter().map(move |c| format!("{s}{c}")))
                .collect();
            all.extend(last.iter().cloned());
        }
        all
    }

    /// Titles and queries that reach every branch: found whole, in two parts at every place,
    /// not at all, several words, repeated letters, Cyrillic, and characters whose lowercase
    /// form is longer or depends on the place in the word.
    fn titles_and_queries() -> (Vec<String>, Vec<String>) {
        let mut titles = all_strings(&['a', 'b', 'c', ' '], 5);
        titles.extend(
            [
                "prompt prd analize",
                "prd add-req prompt",
                "Hello World",
                "Привіт, світе",
                "Адреса Kyiv",
                "İstanbul ΟΔΟΣ",
                "Grüße aus Köln",
            ]
            .map(String::from),
        );
        let mut queries = all_strings(&['a', 'b', 'c'], 4);
        queries.extend(
            [
                "ab c",
                "c  ba",
                "a b c",
                "proprd",
                "pro prd",
                "hw",
                "lohe",
                "світ при",
                "İst",
                "i̇st",
                "οδος",
                "ΟΔΟΣ",
                "kyivадр",
                "GRÜSSE",
                "köln aus",
            ]
            .map(String::from),
        );
        (titles, queries)
    }

    // === the search before TASK-55 ===

    #[test]
    fn test_fuzzy_match_finds_what_it_found_before() {
        let (titles, queries) = titles_and_queries();
        for query in &queries {
            for title in &titles {
                assert_eq!(
                    fuzzy_match(query, title),
                    before::fuzzy_match(query, title),
                    "query {query:?}, title {title:?}"
                );
            }
        }
    }

    #[test]
    fn test_search_without_other_layouts_gives_what_it_gave_before() {
        let (titles, queries) = titles_and_queries();
        let items: Vec<(i64, String, bool)> = titles
            .into_iter()
            .enumerate()
            .map(|(i, t)| (i as i64, t, i % 3 == 0))
            .collect();
        for query in queries.iter().map(String::as_str).chain(["", "  "]) {
            assert_eq!(
                search(query, &items, &no_layouts()),
                before::search(query, &items),
                "query {query:?}"
            );
        }
    }

    #[test]
    fn test_search_with_layouts_keeps_the_results_as_typed_first_and_in_order() {
        let (titles, mut queries) = titles_and_queries();
        queries.extend(["search", "se", "іу", "zoo", "über", "при"].map(String::from));
        let mut items: Vec<(i64, String, bool)> = titles
            .into_iter()
            .enumerate()
            .map(|(i, t)| (i as i64, t, false))
            .collect();
        for (i, title) in ["Search engines", "Відповідь у листі", "zoo", "Über uns"]
            .iter()
            .enumerate()
        {
            items.push((10_000 + i as i64, title.to_string(), false));
        }
        let layouts = en_uk_de();
        for query in &queries {
            let before = before::search(query, &items);
            let now = search(query, &items, &layouts);
            assert_eq!(now[..before.len()], before[..], "query {query:?}");
        }
    }

    // === fuzzy_match_single_term ===

    #[test]
    fn test_single_term_exact_match() {
        let result = fuzzy_match_single_term("hello", "hello");
        assert!(result.is_some());
        let (score, positions) = result.unwrap();
        assert_eq!(positions, vec![0, 1, 2, 3, 4]);
        assert_eq!(score, 50);
    }

    #[test]
    fn test_single_term_subsequence() {
        let result = fuzzy_match_single_term("hlo", "hello");
        assert!(result.is_some());
        let (score, positions) = result.unwrap();
        assert_eq!(positions.len(), 3);
        assert_eq!(score, 30);
        // h=0, l=2 (first l), o=4
        assert_eq!(positions[0], 0);
        assert_eq!(positions[2], 4);
    }

    #[test]
    fn test_single_term_no_match() {
        let result = fuzzy_match_single_term("xyz", "hello");
        assert!(result.is_none());
    }

    #[test]
    fn test_single_term_partial_no_match() {
        // 'h' found but 'z' not found after it
        let result = fuzzy_match_single_term("hz", "hello");
        assert!(result.is_none());
    }

    // === fuzzy_match ===

    #[test]
    fn test_case_insensitive_match() {
        let result = fuzzy_match("HELLO", "hello world");
        assert!(result.is_some());
    }

    #[test]
    fn test_multi_term_and_logic() {
        let result = fuzzy_match("pro prd", "prompt prd analize");
        assert!(result.is_some());
    }

    #[test]
    fn test_multi_term_and_logic_reversed() {
        let result = fuzzy_match("pro prd", "prd add-req prompt");
        assert!(result.is_some());
    }

    #[test]
    fn test_multi_term_one_missing() {
        let result = fuzzy_match("pro xyz", "prompt prd analize");
        assert!(result.is_none());
    }

    #[test]
    fn test_fallback_split_proprd() {
        let result = fuzzy_match("proprd", "prompt prd analize");
        assert!(result.is_some());
    }

    #[test]
    fn test_fallback_score_penalty() {
        // "proprd" cannot directly match "prd add-req prompt" as a subsequence
        // (after p=0,r=1,o=14,p=16 there is no 'r' left → direct match fails → fallback).
        // Fallback: "pro"+"prd" both match → base=30+30=60, penalty=-10 → 50.
        // Direct "pro prd": "pro"=30 + "prd"=30 = 60. Difference must be exactly 10.
        let direct = fuzzy_match("pro prd", "prd add-req prompt").unwrap();
        let fallback = fuzzy_match("proprd", "prd add-req prompt").unwrap();
        assert_eq!(direct.0 - fallback.0, 10);
    }

    #[test]
    fn test_fallback_uses_first_successful_split() {
        // "abc" → tries "a"+"bc" first; result is stable across calls
        let r1 = fuzzy_match("abc", "abcabc");
        let r2 = fuzzy_match("abc", "abcabc");
        assert_eq!(r1, r2);
    }

    #[test]
    fn test_fallback_split_positions() {
        // "proprd" in "prd add-req prompt": "pro" first (p=0, r=1, o=14), then "prd" from the
        // start again (p=0, r=1, d=2).
        let (score, positions) = fuzzy_match("proprd", "prd add-req prompt").unwrap();
        assert_eq!(score, 50);
        assert_eq!(positions, vec![0, 1, 14, 0, 1, 2]);
    }

    #[test]
    fn test_no_fallback_for_multi_term() {
        // "pro xyz" has a space → AND logic only, no fallback
        let result = fuzzy_match("pro xyz", "prompt prd analize");
        assert!(result.is_none());
    }

    #[test]
    fn test_no_match_returns_none() {
        let result = fuzzy_match("xyz", "hello world");
        assert!(result.is_none());
    }

    // === search ===

    #[test]
    fn test_empty_query_returns_all() {
        let items = snippets(&[(1, "alpha", false), (2, "beta", true)]);
        let results = search("", &items, &no_layouts());
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].id, 1);
        assert_eq!(results[1].id, 2);
    }

    #[test]
    fn test_empty_query_score_zero() {
        let items = snippets(&[(1, "alpha", false)]);
        let results = search("", &items, &no_layouts());
        assert_eq!(results[0].score, 0);
        assert!(results[0].matched_positions.is_empty());
    }

    #[test]
    fn test_search_filters_non_matching() {
        let items = snippets(&[(1, "hello world", false), (2, "foo bar", false)]);
        let results = search("hel", &items, &no_layouts());
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, 1);
    }

    #[test]
    fn test_search_sorted_by_score_desc() {
        let items = snippets(&[(1, "abcdef", false), (2, "abc", false)]);
        let results = search("abc", &items, &no_layouts());
        assert!(results[0].score >= results.last().unwrap().score);
    }

    #[test]
    fn test_search_no_results() {
        let items = snippets(&[(1, "hello", false)]);
        let results = search("xyz", &items, &no_layouts());
        assert!(results.is_empty());
    }

    #[test]
    fn test_search_returns_encrypted_flag() {
        let items = snippets(&[(1, "secret", true)]);
        let results = search("sec", &items, &no_layouts());
        assert!(results[0].is_encrypted);
    }

    #[test]
    fn test_search_returns_matched_positions() {
        let items = snippets(&[(1, "hello", false)]);
        let results = search("hlo", &items, &no_layouts());
        assert!(!results[0].matched_positions.is_empty());
    }

    #[test]
    fn test_search_prd_scenario_pro_prd() {
        let items = snippets(&[
            (1, "prompt prd analize", false),
            (2, "prd add-req prompt", false),
            (3, "something else", false),
        ]);
        let results = search("pro prd", &items, &no_layouts());
        assert_eq!(results.len(), 2);
        let ids: Vec<i64> = results.iter().map(|r| r.id).collect();
        assert!(ids.contains(&1));
        assert!(ids.contains(&2));
    }

    #[test]
    fn test_search_prd_scenario_proprd_fallback() {
        let items = snippets(&[
            (1, "prompt prd analize", false),
            (2, "something else", false),
        ]);
        let results = search("proprd", &items, &no_layouts());
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, 1);
    }

    #[test]
    fn test_search_whitespace_only_query() {
        let items = snippets(&[(1, "alpha", false)]);
        let results = search("   ", &items, &no_layouts());
        assert_eq!(results.len(), 1);
    }

    // === a query typed in another layout (TASK-55) ===

    #[test]
    fn test_ukrainian_layout_finds_english_title() {
        let items = snippets(&[(1, "Search engines", false), (2, "Привіт", false)]);
        let results = search("іуфкср", &items, &en_uk_de());
        assert_eq!(ids(&results), vec![1]);
        assert_eq!(results[0].score, 60);
        assert_eq!(results[0].matched_positions, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn test_ukrainian_layout_with_capitals_finds_english_title() {
        let items = snippets(&[(1, "Search engines", false)]);
        assert_eq!(ids(&search("ІУФКСР", &items, &en_uk_de())), vec![1]);
        assert_eq!(ids(&search("Іуфкср", &items, &en_uk_de())), vec![1]);
    }

    #[test]
    fn test_english_layout_finds_ukrainian_title() {
        let items = snippets(&[(1, "Привіт", false), (2, "Search engines", false)]);
        assert_eq!(ids(&search("ghbdsn", &items, &en_uk_de())), vec![1]);
    }

    #[test]
    fn test_german_layout_finds_english_title_on_the_same_keys() {
        // The key of "z" in the English layout types "y" in the German one.
        let items = snippets(&[(1, "zoo", false), (2, "yes", false)]);
        assert_eq!(ids(&search("yoo", &items, &en_uk_de())), vec![1]);
        assert_eq!(ids(&search("zes", &items, &en_uk_de())), vec![2]);
    }

    #[test]
    fn test_english_layout_finds_german_letters() {
        // "über" and "straße" typed with the English layout on the German keys.
        let items = snippets(&[(1, "Über uns", false), (2, "Hauptstraße", false)]);
        assert_eq!(ids(&search("[ber", &items, &en_uk_de())), vec![1]);
        assert_eq!(ids(&search("stra-e", &items, &en_uk_de())), vec![2]);
    }

    #[test]
    fn test_ukrainian_layout_finds_german_title() {
        // "grüße" typed with the Ukrainian layout: ü and ß are on the keys of х and -.
        let items = snippets(&[(1, "Grüße", false)]);
        assert_eq!(ids(&search("пкх-у", &items, &en_uk_de())), vec![1]);
    }

    #[test]
    fn test_query_typed_partly_in_each_layout() {
        // "s" typed in English, the rest in Ukrainian.
        let items = snippets(&[(1, "Search engines", false)]);
        assert_eq!(ids(&search("sуфкср", &items, &en_uk_de())), vec![1]);
    }

    #[test]
    fn test_words_typed_in_different_layouts() {
        let items = snippets(&[(1, "Адреса Kyiv", false), (2, "Search engines", false)]);
        // Both words typed in Ukrainian: the first is right, the second is meant in English.
        assert_eq!(ids(&search("адр лншм", &items, &en_uk_de())), vec![1]);
        // One word in each layout, both meant in English.
        assert_eq!(ids(&search("search утпшту", &items, &en_uk_de())), vec![2]);
    }

    #[test]
    fn test_wrong_layout_word_without_a_space_found_in_two_parts() {
        // "eng sea" typed in Ukrainian without the space: found in two parts, 10 points less.
        let items = snippets(&[(1, "Search engines", false)]);
        let results = search("утпіуф", &items, &en_uk_de());
        assert_eq!(ids(&results), vec![1]);
        assert_eq!(results[0].score, 50);
    }

    #[test]
    fn test_query_with_digits_and_punctuation_in_wrong_layout() {
        // Digits are the same on every layout; the key of "," types "б" in Ukrainian.
        let items = snippets(&[(1, "Invoice 2024, final", false)]);
        assert_eq!(ids(&search("штм 2024б", &items, &en_uk_de())), vec![1]);
    }

    #[test]
    fn test_results_as_typed_come_before_wrong_layout_results() {
        // "іу" as typed is in the Ukrainian title; on the same keys in English it is "se".
        let items = snippets(&[
            (1, "Search engines", false),
            (2, "Відповідь у листі", false),
        ]);
        assert_eq!(ids(&search("іу", &items, &en_uk_de())), vec![2, 1]);
        assert_eq!(ids(&search("se", &items, &en_uk_de())), vec![1, 2]);
    }

    #[test]
    fn test_layout_that_is_not_installed_is_not_used() {
        let items = snippets(&[(1, "zoo", false), (2, "Search engines", false)]);
        let en_uk = LayoutConverter::new(&[en_us(), uk()]);
        // Typed in German: without the German layout, "yoo" is not read as "zoo".
        assert!(search("yoo", &items, &en_uk).is_empty());
        // Typed in Russian, which is not installed: "ы" is on no installed layout.
        assert!(search("ыуфкср", &items, &en_uk).is_empty());
        // Typed in Ukrainian, which is installed.
        assert_eq!(ids(&search("іуфкср", &items, &en_uk)), vec![2]);
    }

    #[test]
    fn test_one_layout_converts_nothing() {
        let items = snippets(&[(1, "Search engines", false)]);
        let en_only = LayoutConverter::new(&[en_us()]);
        assert!(search("іуфкср", &items, &en_only).is_empty());
        assert_eq!(ids(&search("search", &items, &en_only)), vec![1]);
    }

    #[test]
    fn test_wrong_layout_query_finds_every_snippet_the_intended_query_finds() {
        // Every two words of three languages as titles, each pair of words once in each order.
        let words = [
            "search",
            "prompt",
            "zoo",
            "yes",
            "address",
            "привіт",
            "адреса",
            "лист",
            "дякую",
            "grüße",
            "straße",
            "über",
            "köln",
        ];
        let mut items = Vec::new();
        for first in words {
            for second in words {
                if first != second {
                    items.push((items.len() as i64, format!("{first} {second}"), false));
                }
            }
        }
        let layouts = en_uk_de();
        // Each query typed on the keys of the intended one in another layout: "Ukrainian for
        // English" is typed with the Ukrainian layout and meant in English.
        for (typed, intended) in [
            ("іуфкср", "search"), // Ukrainian for English
            ("ghbdsn", "привіт"), // English for Ukrainian
            ("flhtcf", "адреса"), // English for Ukrainian
            ("yoo", "zoo"),       // German for English
            ("zes", "yes"),       // English for German
            ("[ber", "über"),     // English for German
            ("пкх-у", "grüße"),   // Ukrainian for German
            ("k;ln", "köln"),     // English for German
            ("іуфкср ghbdsn", "search привіт"),
            ("зкщ лист", "pro лист"),
        ] {
            let found = ids(&search(typed, &items, &layouts));
            let wanted = ids(&search(intended, &items, &layouts));
            assert!(!wanted.is_empty(), "{intended:?} finds something");
            for id in &wanted {
                assert!(
                    found.contains(id),
                    "{typed:?} finds {:?} like {intended:?}",
                    items[*id as usize].1
                );
            }
        }
    }

    #[test]
    fn test_snippet_found_as_typed_is_listed_once() {
        let items = snippets(&[(1, "search іуфкср", false)]);
        let results = search("іуфкср", &items, &en_uk_de());
        assert_eq!(ids(&results), vec![1]);
        // Found as typed: the Ukrainian letters are marked.
        assert_eq!(results[0].matched_positions, vec![7, 8, 9, 10, 11, 12]);
    }

    // --- Timing report (not run by default) ---

    /// Prints how long searches take in 20,000 titles, before TASK-55 and now with three
    /// layouts. Run it in the release profile:
    /// `cargo test --release --lib timing_report_search -- --ignored --nocapture`
    #[test]
    #[ignore = "timing report, run by hand in the release profile"]
    fn timing_report_search() {
        let words = [
            "search",
            "prompt",
            "address",
            "email",
            "reply",
            "invoice",
            "meeting",
            "draft",
            "адреса",
            "відповідь",
            "привіт",
            "рахунок",
            "зустріч",
            "лист",
            "дякую",
            "робочий",
        ];
        let mut items = Vec::new();
        for i in 0..20_000usize {
            let mut title = String::new();
            for k in 0..(2 + i % 4) {
                let w = words[(i * 7 + k * 13 + i / 16) % words.len()];
                if title.chars().count() + w.chars().count() + 5 > 50 {
                    break;
                }
                title.push_str(w);
                title.push(' ');
            }
            title.push_str(&format!("{i}"));
            items.push((i as i64, title, false));
        }
        let layouts = en_uk_de();
        let median_ms = |run: &dyn Fn() -> usize| {
            let mut samples = Vec::new();
            let mut found = 0;
            for _ in 0..7 {
                let started = std::time::Instant::now();
                found = std::hint::black_box(run());
                samples.push(started.elapsed());
            }
            samples.sort();
            (found, samples[3].as_secs_f64() * 1000.0)
        };
        for query in [
            "search",
            "іуфкср",
            "pro prd",
            "xyzqw",
            "a",
            "адр лншм",
            "ghbdsn",
        ] {
            let (found_before, before_ms) = median_ms(&|| before::search(query, &items).len());
            let (found_now, now_ms) = median_ms(&|| search(query, &items, &layouts).len());
            println!(
                "{query:>10}: before {found_before:>6} found in {before_ms:5.1} ms, \
                 now {found_now:>6} found in {now_ms:5.1} ms"
            );
        }

        // The first search after a start (or after a change of the layouts) reads the tables
        // of the layouts installed on this computer; every other one only asks for the list.
        let installed = crate::keyboard_layouts::InstalledLayouts::default();
        let started = std::time::Instant::now();
        std::hint::black_box(installed.converter());
        let read = started.elapsed();
        let started = std::time::Instant::now();
        std::hint::black_box(installed.converter());
        let again = started.elapsed();
        println!(
            "installed layouts ({}): tables read in {:.2} ms, list checked again in {:.3} ms",
            crate::keyboard_layouts::layout_list().len(),
            read.as_secs_f64() * 1000.0,
            again.as_secs_f64() * 1000.0,
        );
    }
}
