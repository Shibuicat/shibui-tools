use std::path::PathBuf;

use super::page_scraper::{percent_encode, PageScraper};
use crate::utils::html_parser::wiktionary_vi_parser::WiktionaryViHtmlParser;
use crate::utils::http_request::{HttpRequestMaker, PlainHttpRequestMaker};

const PAGE_URL: &str = "https://vi.wiktionary.org/api/rest_v1/page/html/";

pub type WiktionaryViScraper<R = PlainHttpRequestMaker> = PageScraper<R, WiktionaryViHtmlParser>;

impl WiktionaryViScraper {
    pub fn new(html_storage_dir: impl Into<PathBuf>) -> Self {
        Self::with_request_maker(PlainHttpRequestMaker::new(), html_storage_dir)
    }
}

impl<R: HttpRequestMaker> WiktionaryViScraper<R> {
    pub fn with_request_maker(request_maker: R, html_storage_dir: impl Into<PathBuf>) -> Self {
        Self::with_parts(request_maker, WiktionaryViHtmlParser, page_url, html_storage_dir)
    }
}

fn page_url(word: &str) -> String {
    format!("{PAGE_URL}{}", percent_encode(word))
}
