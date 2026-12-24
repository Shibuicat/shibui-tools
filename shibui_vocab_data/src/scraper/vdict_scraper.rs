use std::path::PathBuf;

use super::page_scraper::{percent_encode, PageScraper};
use crate::utils::html_parser::vdict_parser::VdictHtmlParser;
use crate::utils::http_request::{HttpRequestMaker, PlainHttpRequestMaker};

const PAGE_URL: &str = "https://vdict.com/";
const ENGLISH_VIETNAMESE: &str = ",1,0,0.html";

pub type VdictScraper<R = PlainHttpRequestMaker> = PageScraper<R, VdictHtmlParser>;

impl VdictScraper {
    pub fn new(html_storage_dir: impl Into<PathBuf>) -> Self {
        Self::with_request_maker(PlainHttpRequestMaker::new(), html_storage_dir)
    }
}

impl<R: HttpRequestMaker> VdictScraper<R> {
    pub fn with_request_maker(request_maker: R, html_storage_dir: impl Into<PathBuf>) -> Self {
        Self::with_parts(request_maker, VdictHtmlParser, page_url, html_storage_dir)
    }
}

fn page_url(word: &str) -> String {
    format!("{PAGE_URL}{}{ENGLISH_VIETNAMESE}", percent_encode(word))
}
