use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use shibui_vocab_data::scraper::WiktionaryViScraper;
use shibui_vocab_data::utils::http_request::{FetchError, HttpRequestMaker};

const URL: &str = "https://vi.wiktionary.org/api/rest_v1/page/html/advocate";

#[derive(Clone)]
enum Canned {
    Html(String),
    NotFound,
    Broken,
}

#[derive(Clone)]
struct FakeRequestMaker {
    responses: HashMap<String, Canned>,
    requested: Arc<Mutex<Vec<String>>>,
}

impl FakeRequestMaker {
    fn new(responses: &[(&str, Canned)]) -> Self {
        Self {
            responses: responses.iter().map(|(url, canned)| (url.to_string(), canned.clone())).collect(),
            requested: Arc::new(Mutex::new(vec![])),
        }
    }

    fn requested(&self) -> Vec<String> {
        self.requested.lock().unwrap().clone()
    }
}

impl HttpRequestMaker for FakeRequestMaker {
    async fn get(&self, url: &str) -> Result<String, FetchError> {
        self.requested.lock().unwrap().push(url.to_string());
        match self.responses.get(url) {
            Some(Canned::Html(html)) => Ok(html.clone()),
            Some(Canned::Broken) => Err(FetchError::Other(anyhow::anyhow!("connection reset"))),
            _ => Err(FetchError::NotFound(format!("{url} not found"))),
        }
    }
}

fn entry_html() -> String {
    std::fs::read_to_string("tests/fixtures/wiktionary_vi_advocate.html").unwrap()
}

fn scraper(name: &str, responses: &[(&str, Canned)]) -> (WiktionaryViScraper<FakeRequestMaker>, FakeRequestMaker, PathBuf) {
    let dir = std::env::temp_dir().join(format!("shibui_wiktionary_vi_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let maker = FakeRequestMaker::new(responses);
    (WiktionaryViScraper::with_request_maker(maker.clone(), &dir), maker, dir)
}

#[tokio::test]
async fn a_word_is_fetched_from_the_vietnamese_rest_page_and_parsed() {
    let (scraper, maker, _) = scraper("fetch", &[(URL, Canned::Html(entry_html()))]);

    let definition = scraper.fetch("advocate").await.unwrap().unwrap();

    assert_eq!(definition.word, "advocate");
    assert_eq!(maker.requested(), vec![URL.to_owned()]);
}

#[tokio::test]
async fn the_word_is_percent_encoded_in_the_address() {
    let (scraper, maker, _) = scraper("encode", &[]);

    let _ = scraper.fetch("ice cream").await;

    assert_eq!(maker.requested(), vec!["https://vi.wiktionary.org/api/rest_v1/page/html/ice%20cream".to_owned()]);
}

#[tokio::test]
async fn a_missing_page_is_not_found_not_an_error() {
    let (scraper, _, _) = scraper("missing", &[(URL, Canned::NotFound)]);

    assert!(scraper.fetch("advocate").await.unwrap().is_none());
}

#[tokio::test]
async fn a_page_without_an_english_entry_is_not_found() {
    let page = "<section><h2 id=\"Tiếng_Pháp\">Tiếng Pháp</h2></section>".to_owned();
    let (scraper, _, _) = scraper("french", &[(URL, Canned::Html(page))]);

    assert!(scraper.fetch("advocate").await.unwrap().is_none());
}

#[tokio::test]
async fn a_network_failure_is_an_error_so_the_word_is_retried_later() {
    let (scraper, _, _) = scraper("broken", &[(URL, Canned::Broken)]);

    assert!(scraper.fetch("advocate").await.is_err());
}

#[tokio::test]
async fn the_kept_fragment_is_stored_and_used_instead_of_a_second_request() {
    let (scraper, maker, dir) = scraper("cache", &[(URL, Canned::Html(entry_html()))]);

    scraper.fetch("advocate").await.unwrap().unwrap();
    let again = scraper.fetch("advocate").await.unwrap().unwrap();

    assert!(dir.join("advocate.html").exists());
    assert_eq!(maker.requested().len(), 1);
    assert_eq!(again.word, "advocate");
}

const LOWER_URL: &str = "https://vi.wiktionary.org/api/rest_v1/page/html/saturday";
const UPPER_URL: &str = "https://vi.wiktionary.org/api/rest_v1/page/html/Saturday";

fn saturday_html() -> String {
    std::fs::read_to_string("tests/fixtures/wiktionary_vi_saturday.html").unwrap()
}

#[tokio::test]
async fn a_word_missing_in_lower_case_is_tried_capitalised() {
    let (scraper, maker, _) =
        scraper("capital", &[(LOWER_URL, Canned::NotFound), (UPPER_URL, Canned::Html(saturday_html()))]);

    let definition = scraper.fetch_or_capitalized("saturday").await.unwrap().unwrap();

    assert_eq!(definition.word, "Saturday");
    assert_eq!(maker.requested(), vec![LOWER_URL.to_owned(), UPPER_URL.to_owned()]);
}

#[tokio::test]
async fn a_word_found_in_lower_case_is_not_tried_again() {
    let (scraper, maker, _) = scraper("lower", &[(URL, Canned::Html(entry_html()))]);

    scraper.fetch_or_capitalized("advocate").await.unwrap().unwrap();

    assert_eq!(maker.requested(), vec![URL.to_owned()]);
}

#[tokio::test]
async fn a_word_missing_in_both_cases_is_not_found_after_two_requests() {
    let (scraper, maker, _) = scraper("both", &[]);

    assert!(scraper.fetch_or_capitalized("zzzzqx").await.unwrap().is_none());
    assert_eq!(maker.requested().len(), 2);
}

#[tokio::test]
async fn a_network_failure_on_the_lower_case_request_is_an_error_not_a_second_try() {
    let (scraper, maker, _) = scraper("broke", &[(LOWER_URL, Canned::Broken)]);

    assert!(scraper.fetch_or_capitalized("saturday").await.is_err());
    assert_eq!(maker.requested().len(), 1);
}

#[tokio::test]
async fn the_page_found_capitalised_is_cached_so_the_next_lookup_needs_no_request() {
    let (scraper, maker, _) =
        scraper("capcache", &[(LOWER_URL, Canned::NotFound), (UPPER_URL, Canned::Html(saturday_html()))]);

    scraper.fetch_or_capitalized("saturday").await.unwrap().unwrap();
    scraper.fetch_or_capitalized("saturday").await.unwrap().unwrap();

    assert_eq!(maker.requested().len(), 2);
}
