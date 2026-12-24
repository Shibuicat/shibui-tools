use std::path::PathBuf;

use super::page_scraper::{percent_encode, PageScraper};
use crate::utils::html_parser::cambridge_vi_parser::CambridgeViHtmlParser;
use crate::utils::http_request::{ChallengeHttpRequestMaker, HttpRequestMaker};

pub const WARM_UP_URL: &str = "https://dictionary.cambridge.org/vi/";
const PAGE_URL: &str = "https://dictionary.cambridge.org/vi/dictionary/english-vietnamese/";

pub type CambridgeViScraper<R = ChallengeHttpRequestMaker> = PageScraper<R, CambridgeViHtmlParser>;

impl CambridgeViScraper {
    pub fn new(html_storage_dir: impl Into<PathBuf>) -> Self {
        Self::with_request_maker(ChallengeHttpRequestMaker::new(WARM_UP_URL), html_storage_dir)
    }
}

impl<R: HttpRequestMaker> CambridgeViScraper<R> {
    pub fn with_request_maker(request_maker: R, html_storage_dir: impl Into<PathBuf>) -> Self {
        Self::with_parts(request_maker, CambridgeViHtmlParser, page_url, html_storage_dir)
    }
}

fn page_url(word: &str) -> String {
    let slug = word.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("-");
    format!("{PAGE_URL}{}", percent_encode(&slug))
}
