use anyhow::bail;
use scraper::{ElementRef, Html};

use super::html_dom::{child_elements, has_class, select_all, select_first, text_of};
use super::wiktionary_fragment::clean_html_with;
use super::{HtmlParser, WordNotFoundError};
use crate::scraper::{
    Class, ClassDefinition, Label, Section, SectionItem, WordClass, WordContext, WordDefinition, WordExplanation,
    WordUsageExample,
};

const KEPT_ATTRIBUTES: [&str; 3] = ["class", "href", "lang"];
const DROPPED_TAGS: [&str; 8] = ["ins", "iframe", "aside", "nav", "button", "figure", "svg", "template"];
const DROPPED_CLASSES: [&str; 2] = ["word-entry-top-ad", "word-entry-tools"];

const PARTS_OF_SPEECH: [(&str, &str); 8] = [
    ("danh từ", "noun"),
    ("động từ", "verb"),
    ("tính từ", "adjective"),
    ("phó từ", "adverb"),
    ("trạng từ", "adverb"),
    ("đại từ", "pronounce"),
    ("thán từ", "exclamation"),
    ("định từ", "determiner"),
];

#[derive(Clone)]
pub struct VdictHtmlParser;

impl HtmlParser for VdictHtmlParser {
    type Output = WordDefinition;

    fn parse(&self, html_content: &str) -> anyhow::Result<Self::Output> {
        let document = Html::parse_document(html_content);
        let Some(article) = select_first(document.root_element(), "article.word-entry") else {
            bail!(WordNotFoundError);
        };

        let classes = select_all(article, "section.unified-senses")
            .into_iter()
            .filter_map(class_of)
            .collect::<Vec<_>>();
        let mut sections = Vec::new();
        sections.extend(pronunciation_section(article));
        sections.extend(phrase_section(article));
        sections.extend(notes_section(article));
        sections.extend(relation_sections(article));

        let headword = select_first(article, "h1").map(text_of).unwrap_or_default();
        let definition = WordDefinition {
            extracted_html: Some(clean_html_with(article, &KEPT_ATTRIBUTES, &is_dropped)),
            ..WordDefinition::new(headword, classes, sections)
        };
        if !definition.has_meanings() {
            bail!(WordNotFoundError);
        }
        Ok(definition)
    }
}

fn is_dropped(element: ElementRef) -> bool {
    DROPPED_TAGS.contains(&element.value().name()) || DROPPED_CLASSES.iter().any(|class| has_class(element, class))
}

fn class_of(section: ElementRef) -> Option<WordClass> {
    let heading = select_first(section, "h2.word-type").map(text_of).unwrap_or_default();
    let meanings = select_all(section, "ol.meanings-list > li.meaning")
        .into_iter()
        .map(meaning_of)
        .filter(|meaning| !meaning.explanation.is_empty())
        .collect::<Vec<_>>();
    if meanings.is_empty() {
        return None;
    }

    let class_name = PARTS_OF_SPEECH
        .iter()
        .find(|(label, _)| *label == heading.to_lowercase())
        .map(|(_, name)| Class::from(*name))
        .unwrap_or(Class::Undefined(heading));
    Some(WordClass::new(
        class_name,
        vec![ClassDefinition { contexts: vec![WordContext { description: None, meanings }] }],
        Vec::new(),
    ))
}

fn meaning_of(item: ElementRef) -> WordExplanation {
    let headline = select_first(item, ".unified-translation").map(text_of).unwrap_or_default();
    let sentence = select_first(item, ".unified-explanation").map(text_of).unwrap_or_default();
    let (explanation, notes) = match (headline.is_empty(), sentence.is_empty()) {
        (true, _) => (sentence, Vec::new()),
        (false, true) => (headline, Vec::new()),
        (false, false) => (headline, vec![sentence]),
    };

    let mut meaning = WordExplanation::new(explanation, select_all(item, "li.example").into_iter().filter_map(example_of).collect());
    meaning.notes = notes;
    meaning.labels = select_all(item, ".unified-sense-labels .unified-label")
        .into_iter()
        .map(text_of)
        .filter(|text| !text.is_empty())
        .map(label_of)
        .collect();
    meaning
}

fn label_of(text: String) -> Label {
    let lowered = text.to_lowercase();
    let kind = if lowered.starts_with("bất quy tắc") {
        "irregular"
    } else if lowered == "ngoại động từ" || lowered == "nội động từ" {
        "grammar"
    } else {
        "field"
    };
    Label { kind: kind.to_owned(), text }
}

fn example_of(example: ElementRef) -> Option<WordUsageExample> {
    let english = child_elements(example).find(|child| !has_class(*child, "translation")).map(text_of)?;
    let vietnamese = select_first(example, ".translation").map(text_of).filter(|text| !text.is_empty());
    (!english.is_empty()).then(|| WordUsageExample { translation: vietnamese, ..WordUsageExample::plain(english) })
}

fn pronunciation_section(article: ElementRef) -> Option<Section> {
    let items = select_all(article, ".unified-pronunciation")
        .into_iter()
        .filter_map(|pronunciation| {
            let ipa = select_first(pronunciation, ".ipa").map(text_of).filter(|text| !text.is_empty())?;
            let label = select_first(pronunciation, ".pronunciation-label").map(text_of).filter(|text| !text.is_empty());
            Some(SectionItem { label, ..SectionItem::new(ipa, None) })
        })
        .collect::<Vec<_>>();
    (!items.is_empty()).then(|| Section {
        key: Some("pronunciation".to_owned()),
        label: "Phát âm".to_owned(),
        class_name: None,
        items,
    })
}

fn phrase_section(article: ElementRef) -> Option<Section> {
    let items = select_all(article, "section.unified-phrases li.unified-phrase")
        .into_iter()
        .filter_map(|phrase| {
            let text = select_first(phrase, "strong").map(text_of).filter(|text| !text.is_empty())?;
            Some(SectionItem {
                label: select_first(phrase, ".unified-label").map(text_of).filter(|label| !label.is_empty()),
                description: select_first(phrase, "div").map(text_of).filter(|description| !description.is_empty()),
                ..SectionItem::new(text, None)
            })
        })
        .collect::<Vec<_>>();
    (!items.is_empty()).then(|| Section {
        key: Some("idiom".to_owned()),
        label: "Cụm từ và thành ngữ".to_owned(),
        class_name: None,
        items,
    })
}

fn notes_section(article: ElementRef) -> Option<Section> {
    let items = select_all(article, "section.unified-notes li")
        .into_iter()
        .map(text_of)
        .filter(|text| !text.is_empty())
        .map(|text| SectionItem::new(text, None))
        .collect::<Vec<_>>();
    (!items.is_empty()).then(|| Section {
        key: Some("usage-note".to_owned()),
        label: "Lưu ý sử dụng".to_owned(),
        class_name: None,
        items,
    })
}

fn relation_sections(article: ElementRef) -> Vec<Section> {
    select_all(article, ".word-relations-panel .relation-group")
        .into_iter()
        .filter_map(|group| {
            let label = select_first(group, ".relation-title").map(text_of).unwrap_or_default();
            let items = select_all(group, ".relation-chips li")
                .into_iter()
                .map(|chip| SectionItem::new(text_of(chip), None))
                .filter(|item| !item.text.is_empty())
                .collect::<Vec<_>>();
            let key = match label.to_lowercase() {
                text if text.contains("đồng nghĩa") => "synonym",
                text if text.contains("trái nghĩa") => "antonym",
                text if text.contains("tương tự") => "similar",
                _ => return None,
            };
            (!items.is_empty()).then(|| Section { key: Some(key.to_owned()), label, class_name: None, items })
        })
        .collect()
}
