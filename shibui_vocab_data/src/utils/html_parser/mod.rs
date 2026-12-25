mod cambridge_senses;
mod cambridge_sections;
mod cambridge_terms;
mod collins_audio;
mod collins_fragment;
pub mod collins_parser;
mod collins_sections;
mod collins_senses;
mod dictionary_com_fragment;
pub mod dictionary_com_parser;
mod dictionary_com_sections;
mod dictionary_com_senses;
pub mod cambridge_parser;
pub mod cambridge_vi_parser;
mod html_dom;
mod merriam_webster_fragment;
pub mod merriam_webster_parser;
mod merriam_webster_sections;
mod merriam_webster_senses;
mod oxford_fragment;
pub mod oxford_parser;
mod oxford_pronunciation;
mod oxford_sections;
mod oxford_senses;
mod wiktionary_fragment;
mod wiktionary_pronunciation;
mod wiktionary_senses;
pub mod vdict_parser;
pub mod wiktionary_parser;
pub mod wiktionary_vi_parser;

#[derive(Debug)]
pub struct WordNotFoundError;

impl std::fmt::Display for WordNotFoundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Word doesn't exist")
    }
}

impl std::error::Error for WordNotFoundError {}

pub trait HtmlParser {
    type Output;
    fn parse(&self, html_content: &str) -> anyhow::Result<Self::Output>;

    fn parse_for(&self, _requested_word: &str, html_content: &str) -> anyhow::Result<Self::Output> {
        self.parse(html_content)
    }
}

pub fn parse_by_source(source: &str, html: &str) -> anyhow::Result<crate::scraper::WordDefinition> {
    match source {
        "cambridge" => cambridge_parser::CambridgeHtmlParser.parse(html),
        "cambridge-vi" => cambridge_vi_parser::CambridgeViHtmlParser.parse(html),
        "collins" => collins_parser::CollinsHtmlParser.parse(html),
        "dictionary-com" => dictionary_com_parser::DictionaryComHtmlParser.parse(html),
        "merriam-webster" => merriam_webster_parser::MerriamWebsterHtmlParser.parse(html),
        "oxford" => oxford_parser::OxfordHtmlParser.parse(html),
        "wiktionary" => wiktionary_parser::WiktionaryHtmlParser.parse(html),
        "vdict" => vdict_parser::VdictHtmlParser.parse(html),
        "wiktionary-vi" => wiktionary_vi_parser::WiktionaryViHtmlParser.parse(html),
        other => anyhow::bail!("unknown source {other}"),
    }
}
