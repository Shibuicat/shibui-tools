use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;

use axum::{routing::get, Router};
use shibui_vocab_data::lookup_queue::{LookupBackend, LookupSettings, QueuedWordLookup, WordLookup};
use shibui_vocab_data::scraper::page_scraper::PageScraper;
use shibui_vocab_data::scraper::{CambridgeDictionaryScraper, CambridgeViScraper, CollinsScraper, DictionaryComScraper, MerriamWebsterScraper, OxfordScraper, WiktionaryScraper, WiktionaryViScraper, VdictScraper, WordDefinition};
use shibui_vocab_data::utils::http_request::ChallengeHttpRequestMaker;
use shibui_vocab_data::utils::html_parser::HtmlParser;
use shibui_vocab_data::utils::http_request::HttpRequestMaker;
mod routes;

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    let html_storage_dir =
        std::env::var("HTML_STORAGE_DIR").unwrap_or_else(|_| "./html_storage".to_string());
    println!("Storing fetched HTML under {html_storage_dir}");

    let fetcher = Arc::new(Fetcher::new(CambridgeDictionaryScraper::new(html_storage_dir)));
    fetcher.start_session().await;

    let wiktionary_storage_dir = std::env::var("WIKTIONARY_HTML_STORAGE_DIR")
        .unwrap_or_else(|_| "./html_storage_wiktionary".to_string());
    println!("Storing fetched Wiktionary HTML under {wiktionary_storage_dir}");
    let wiktionary = Arc::new(PageFetcher::new(WiktionaryScraper::new(wiktionary_storage_dir)));

    let wiktionary_vi_storage_dir = std::env::var("WIKTIONARY_VI_HTML_STORAGE_DIR")
        .unwrap_or_else(|_| "./html_storage_wiktionary_vi".to_string());
    println!("Storing fetched Vietnamese Wiktionary HTML under {wiktionary_vi_storage_dir}");
    let wiktionary_vi = Arc::new(CapitalizedPageFetcher::new(WiktionaryViScraper::new(wiktionary_vi_storage_dir)));

    let vdict_storage_dir =
        std::env::var("VDICT_HTML_STORAGE_DIR").unwrap_or_else(|_| "./html_storage_vdict".to_string());
    println!("Storing fetched vdict HTML under {vdict_storage_dir}");
    let vdict = Arc::new(PageFetcher::new(VdictScraper::new(vdict_storage_dir)));

    let cambridge_vi_storage_dir = std::env::var("CAMBRIDGE_VI_HTML_STORAGE_DIR")
        .unwrap_or_else(|_| "./html_storage_cambridge_vi".to_string());
    println!("Storing fetched Cambridge English-Vietnamese HTML under {cambridge_vi_storage_dir}");
    let cambridge_vi = Arc::new(SessionPageFetcher::new(CambridgeViScraper::new(cambridge_vi_storage_dir)));
    cambridge_vi.start_session().await;

    let oxford_storage_dir =
        std::env::var("OXFORD_HTML_STORAGE_DIR").unwrap_or_else(|_| "./html_storage_oxford".to_string());
    println!("Storing fetched Oxford HTML under {oxford_storage_dir}");
    let oxford = Arc::new(PageFetcher::new(OxfordScraper::new(oxford_storage_dir)));

    let merriam_webster_storage_dir = std::env::var("MERRIAM_WEBSTER_HTML_STORAGE_DIR")
        .unwrap_or_else(|_| "./html_storage_merriam_webster".to_string());
    println!("Storing fetched Merriam-Webster HTML under {merriam_webster_storage_dir}");
    let merriam_webster = Arc::new(SessionPageFetcher::new(MerriamWebsterScraper::new(merriam_webster_storage_dir)));
    merriam_webster.start_session().await;

    let collins_storage_dir =
        std::env::var("COLLINS_HTML_STORAGE_DIR").unwrap_or_else(|_| "./html_storage_collins".to_string());
    println!("Storing fetched Collins HTML under {collins_storage_dir}");
    let collins = Arc::new(SessionPageFetcher::new(CollinsScraper::new(collins_storage_dir)));
    collins.start_session().await;

    let dictionary_com_storage_dir = std::env::var("DICTIONARY_COM_HTML_STORAGE_DIR")
        .unwrap_or_else(|_| "./html_storage_dictionary_com".to_string());
    println!("Storing fetched Dictionary.com HTML under {dictionary_com_storage_dir}");
    let dictionary_com = Arc::new(PageFetcher::new(DictionaryComScraper::new(dictionary_com_storage_dir)));

    let settings = LookupSettings::from_env();
    let lookups: HashMap<String, Box<dyn WordLookup>> = HashMap::from([
        (routes::cambridge_dic::DEFAULT_SOURCE.to_owned(), Box::new(QueuedWordLookup::start(fetcher, settings)) as Box<dyn WordLookup>),
        ("wiktionary".to_owned(), Box::new(QueuedWordLookup::start(wiktionary, settings)) as Box<dyn WordLookup>),
        ("wiktionary-vi".to_owned(), Box::new(QueuedWordLookup::start(wiktionary_vi, settings)) as Box<dyn WordLookup>),
        ("vdict".to_owned(), Box::new(QueuedWordLookup::start(vdict, settings)) as Box<dyn WordLookup>),
        ("cambridge-vi".to_owned(), Box::new(QueuedWordLookup::start(cambridge_vi, settings)) as Box<dyn WordLookup>),
        ("oxford".to_owned(), Box::new(QueuedWordLookup::start(oxford, settings)) as Box<dyn WordLookup>),
        ("collins".to_owned(), Box::new(QueuedWordLookup::start(collins, settings)) as Box<dyn WordLookup>),
        ("dictionary-com".to_owned(), Box::new(QueuedWordLookup::start(dictionary_com, settings)) as Box<dyn WordLookup>),
        ("merriam-webster".to_owned(), Box::new(QueuedWordLookup::start(merriam_webster, settings)) as Box<dyn WordLookup>),
    ]);
    let shared_state = Arc::new(AppState { lookups });

    let app = Router::new().route(
        "/query",
        get({
            let shared_state = Arc::clone(&shared_state);
            move |query| routes::cambridge_dic::get_word(query, shared_state)
        }),
    );

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3001").await.unwrap();
    println!("Listening on 3001");
    axum::serve(listener, app).await.unwrap();
}

pub struct AppState {
    lookups: HashMap<String, Box<dyn WordLookup>>,
}

pub struct PageFetcher<R, P> {
    scraper: PageScraper<R, P>,
}

impl<R, P> PageFetcher<R, P> {
    pub fn new(scraper: PageScraper<R, P>) -> Self {
        Self { scraper }
    }
}

impl<R, P> LookupBackend for PageFetcher<R, P>
where
    R: HttpRequestMaker + Send + Sync + 'static,
    P: HtmlParser<Output = WordDefinition> + Send + Sync + 'static,
{
    fn fetch(&self, word: &str) -> impl Future<Output = anyhow::Result<Option<WordDefinition>>> + Send {
        self.scraper.fetch(word)
    }

    fn rotate_session(&self) -> impl Future<Output = ()> + Send {
        async {}
    }

    fn release_session(&self) -> impl Future<Output = ()> + Send {
        async {}
    }
}

pub struct CapitalizedPageFetcher<R, P> {
    scraper: PageScraper<R, P>,
}

impl<R, P> CapitalizedPageFetcher<R, P> {
    pub fn new(scraper: PageScraper<R, P>) -> Self {
        Self { scraper }
    }
}

impl<R, P> LookupBackend for CapitalizedPageFetcher<R, P>
where
    R: HttpRequestMaker + Send + Sync + 'static,
    P: HtmlParser<Output = WordDefinition> + Send + Sync + 'static,
{
    fn fetch(&self, word: &str) -> impl Future<Output = anyhow::Result<Option<WordDefinition>>> + Send {
        self.scraper.fetch_or_capitalized(word)
    }

    fn rotate_session(&self) -> impl Future<Output = ()> + Send {
        async {}
    }

    fn release_session(&self) -> impl Future<Output = ()> + Send {
        async {}
    }
}

pub struct SessionPageFetcher<P> {
    scraper: PageScraper<ChallengeHttpRequestMaker, P>,
}

impl<P: HtmlParser<Output = WordDefinition>> SessionPageFetcher<P> {
    pub fn new(scraper: PageScraper<ChallengeHttpRequestMaker, P>) -> Self {
        Self { scraper }
    }

    pub async fn start_session(&self) {
        self.scraper.request_maker().start_session().await;
    }
}

impl<P> LookupBackend for SessionPageFetcher<P>
where
    P: HtmlParser<Output = WordDefinition> + Send + Sync + 'static,
{
    fn fetch(&self, word: &str) -> impl Future<Output = anyhow::Result<Option<WordDefinition>>> + Send {
        self.scraper.fetch(word)
    }

    fn rotate_session(&self) -> impl Future<Output = ()> + Send {
        self.scraper.request_maker().recycle_session()
    }

    fn release_session(&self) -> impl Future<Output = ()> + Send {
        self.scraper.request_maker().release_session()
    }
}

pub struct Fetcher {
    scraper: CambridgeDictionaryScraper,
}

impl Fetcher {
    pub fn new(scraper: CambridgeDictionaryScraper) -> Self {
        Self { scraper }
    }

    pub async fn start_session(&self) {
        self.scraper.start_flaresolverr_session().await;
    }
}

impl LookupBackend for Fetcher {
    fn fetch(&self, word: &str) -> impl Future<Output = anyhow::Result<Option<WordDefinition>>> + Send {
        self.scraper.fetch(word)
    }

    fn rotate_session(&self) -> impl Future<Output = ()> + Send {
        self.scraper.recycle_flaresolverr_session()
    }

    fn release_session(&self) -> impl Future<Output = ()> + Send {
        self.scraper.release_flaresolverr_session()
    }
}
