use scraper::ElementRef;

use super::html_dom::{select_all, text_of};
use crate::scraper::{Region, WordPronounce};

const ORDER: [Region; 2] = [Region::UK, Region::US];
const UK_WORDS: [&str; 4] = ["uk", "british", "received", "rp"];
const US_WORDS: [&str; 3] = ["us", "american", "ga"];
const UK_PLACES: [&str; 2] = ["england", "london"];
const US_PLACES: [&str; 7] = [
    "new england", "new york", "new jersey", "north carolina", "california", "texas", "chicago",
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Match {
    General,
    Regional,
}

struct PronunciationLine {
    label: Option<String>,
    ipa: Option<String>,
    audio: Option<String>,
}

pub fn pronounces_of(section: ElementRef) -> Vec<WordPronounce> {
    let lines = select_all(section, "li").into_iter().map(line_of).collect::<Vec<_>>();

    ORDER
        .iter()
        .filter_map(|region| pronounce_for(region, &lines))
        .collect()
}

fn pronounce_for(region: &Region, lines: &[PronunciationLine]) -> Option<WordPronounce> {
    let mut matching = lines
        .iter()
        .filter_map(|line| match_of(line.label.as_deref(), region).map(|found| (found, line)))
        .collect::<Vec<_>>();
    matching.sort_by_key(|(found, _)| *found);

    let ipa = matching.iter().find_map(|(_, line)| line.ipa.clone());
    let link = matching.iter().find_map(|(_, line)| line.audio.clone());
    (ipa.is_some() || link.is_some()).then(|| WordPronounce {
        region: region.clone(),
        ipa: ipa.unwrap_or_default(),
        link: link.unwrap_or_default(),
    })
}

fn line_of(item: ElementRef) -> PronunciationLine {
    PronunciationLine {
        label: label_of(item),
        ipa: own(item, "span.IPA").map(text_of).filter(|text| !text.is_empty() && !text.starts_with('-')),
        audio: own(item, "audio source[type=\"audio/mpeg\"]")
            .and_then(|source| source.value().attr("src"))
            .map(path_of),
    }
}

fn own<'a>(item: ElementRef<'a>, css: &str) -> Option<ElementRef<'a>> {
    select_all(item, css)
        .into_iter()
        .find(|found| enclosing_lines(*found).next() == Some(item))
}

fn enclosing_lines<'a>(element: ElementRef<'a>) -> impl Iterator<Item = ElementRef<'a>> {
    element
        .ancestors()
        .filter_map(ElementRef::wrap)
        .filter(|ancestor| ancestor.value().name() == "li")
}

fn label_of(item: ElementRef) -> Option<String> {
    std::iter::once(item).chain(enclosing_lines(item)).find_map(|line| {
        own(line, "span.usage-label-accent")
            .map(text_of)
            .filter(|text| !text.is_empty())
    })
}

fn match_of(label: Option<&str>, region: &Region) -> Option<Match> {
    let Some(label) = label else {
        return Some(Match::General);
    };
    let lowered = label.to_lowercase();
    let words = lowered.split(|c: char| !c.is_alphanumeric()).collect::<Vec<_>>();
    let (general, places, searched) = match region {
        Region::UK => (&UK_WORDS[..], &UK_PLACES[..], lowered.replace("new england", "")),
        Region::US => (&US_WORDS[..], &US_PLACES[..], lowered.clone()),
    };

    if general.iter().any(|word| words.contains(word)) {
        Some(Match::General)
    } else {
        places
            .iter()
            .any(|place| searched.contains(place))
            .then_some(Match::Regional)
    }
}

fn path_of(source: &str) -> String {
    let without_query = source.split('?').next().unwrap_or(source);
    let without_scheme = without_query
        .strip_prefix("https:")
        .or_else(|| without_query.strip_prefix("http:"))
        .unwrap_or(without_query);
    match without_scheme.strip_prefix("//") {
        Some(rest) => rest.find('/').map(|slash| rest[slash..].to_owned()).unwrap_or_default(),
        None => without_scheme.to_owned(),
    }
}
