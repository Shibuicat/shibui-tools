use anyhow::bail;
use scraper::{ElementRef, Html, Selector};

use super::html_dom::{child_elements, child_sections, heading_of, select_all, select_first, text_of, text_without};
use super::wiktionary_fragment::clean_html;
use super::{HtmlParser, WordNotFoundError};
use crate::scraper::{
    Class, ClassDefinition, Section, SectionItem, WordClass, WordContext, WordDefinition, WordExplanation,
    WordUsageExample,
};

const ENGLISH_SECTION: &str = "Tiếng_Anh";
const PRONUNCIATION: &str = "Cách_phát_âm";
const ETYMOLOGY: &str = "Từ_nguyên";
const IDIOMS: &str = "Thành_ngữ";
const EXAMPLE_SEPARATOR: &str = " — ";

const PARTS_OF_SPEECH: [(&str, &str, Option<&str>); 9] = [
    ("Danh_từ", "noun", None),
    ("Động_từ", "verb", None),
    ("Ngoại_động_từ", "verb", Some("Ngoại động từ")),
    ("Nội_động_từ", "verb", Some("Nội động từ")),
    ("Tính_từ", "adjective", None),
    ("Phó_từ", "adverb", None),
    ("Đại_từ", "pronounce", None),
    ("Thán_từ", "exclamation", None),
    ("Định_từ", "determiner", None),
];

const RELATIONS: [(&str, &str); 8] = [
    ("Đồng_nghĩa", "synonym"),
    ("Trái_nghĩa", "antonym"),
    ("Thượng_danh", "hypernym"),
    ("Hạ_danh", "hyponym"),
    ("Từ_dẫn_xuất", "derived"),
    ("Từ_phái_sinh", "derived"),
    ("Từ_liên_hệ", "related"),
    ("Từ_đảo_chữ", "anagram"),
];

#[derive(Clone)]
pub struct WiktionaryViHtmlParser;

impl HtmlParser for WiktionaryViHtmlParser {
    type Output = WordDefinition;

    fn parse_for(&self, requested_word: &str, html_content: &str) -> anyhow::Result<Self::Output> {
        self.parse(html_content).map(|definition| match definition.word.is_empty() {
            true => WordDefinition { word: requested_word.to_owned(), ..definition },
            false => definition,
        })
    }

    fn parse(&self, html_content: &str) -> anyhow::Result<Self::Output> {
        let document = Html::parse_document(html_content);
        let Some(english) = english_section(&document) else {
            bail!(WordNotFoundError);
        };

        let mut classes = Vec::new();
        let mut sections = Vec::new();
        child_sections(english).for_each(|section| {
            let key = key_of(section);
            if key == PRONUNCIATION {
                sections.extend(pronunciation_section(english));
            } else if key == ETYMOLOGY {
                sections.extend(etymology_section(section));
            } else if let Some(class) = class_of(section, &key) {
                let class_name = class_name_of(&class);
                child_sections(section).for_each(|nested| sections.extend(nested_section(nested, Some(&class_name))));
                classes.push(class);
            } else {
                sections.extend(nested_section(section, None));
            }
        });

        let definition = WordDefinition {
            extracted_html: Some(clean_html(english)),
            ..WordDefinition::new(headword_of(english).unwrap_or_default(), classes, sections)
        };
        if !definition.has_meanings() {
            bail!(WordNotFoundError);
        }
        Ok(definition)
    }
}

fn english_section(document: &Html) -> Option<ElementRef> {
    let selector = Selector::parse("section").unwrap();
    document.select(&selector).find(|section| {
        heading_of(*section).is_some_and(|heading| heading.value().attr("id") == Some(ENGLISH_SECTION))
    })
}

fn key_of(section: ElementRef) -> String {
    let id = heading_of(section).and_then(|heading| heading.value().attr("id")).unwrap_or_default();
    match id.rsplit_once('_') {
        Some((base, number)) if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) => base.to_owned(),
        _ => id.to_owned(),
    }
}

fn headword_of(english: ElementRef) -> Option<String> {
    child_sections(english)
        .filter(|section| child_elements(*section).any(|child| child.value().name() == "ol"))
        .find_map(|section| {
            let line = child_elements(section).find(|child| child.value().name() == "p")?;
            select_first(line, "strong.headword").or_else(|| select_first(line, "b"))
        })
        .map(text_of)
}

fn pronunciation_section(english: ElementRef) -> Option<Section> {
    let mut items: Vec<SectionItem> = Vec::new();
    let mut add = |item: SectionItem| {
        if !items.iter().any(|existing| existing.text == item.text) {
            items.push(item);
        }
    };

    child_sections(english)
        .filter(|section| key_of(*section) == PRONUNCIATION)
        .flat_map(|section| select_all(section, "li"))
        .for_each(|line| {
            let label = regional_label(line);
            ipa_of(line).into_iter().for_each(|ipa| {
                add(SectionItem { label: label.clone(), ..SectionItem::new(ipa, None) });
            });
        });
    select_all(english, "span.IPA")
        .into_iter()
        .map(text_of)
        .filter(|ipa| !ipa.is_empty())
        .for_each(|ipa| add(SectionItem::new(ipa, None)));

    (!items.is_empty()).then(|| Section {
        key: Some("pronunciation".to_owned()),
        label: "Cách phát âm".to_owned(),
        class_name: None,
        items,
    })
}

fn ipa_of(line: ElementRef) -> Vec<String> {
    select_all(line, "span")
        .into_iter()
        .filter(|span| child_elements(*span).next().is_none())
        .map(text_of)
        .filter(|text| is_ipa(text))
        .collect()
}

fn is_ipa(text: &str) -> bool {
    text.chars().count() > 2
        && ((text.starts_with('/') && text.ends_with('/')) || (text.starts_with('[') && text.ends_with(']')))
}

fn regional_label(line: ElementRef) -> Option<String> {
    let text = text_of(line);
    let inner = text.strip_prefix('(')?.split_once(')')?.0.trim().to_owned();
    Some(inner).filter(|label| !label.is_empty())
}

fn etymology_section(section: ElementRef) -> Option<Section> {
    let items = child_elements(section)
        .filter(|child| child.value().name() == "p")
        .map(text_of)
        .filter(|text| !text.is_empty())
        .map(|text| SectionItem::new(text, None))
        .collect::<Vec<_>>();
    (!items.is_empty()).then(|| Section {
        key: Some("etymology".to_owned()),
        label: "Từ nguyên".to_owned(),
        class_name: None,
        items,
    })
}

fn class_of(section: ElementRef, key: &str) -> Option<WordClass> {
    let list = child_elements(section).find(|child| child.value().name() == "ol")?;
    let meanings = list_items(list).map(meaning_of).collect::<Vec<_>>();
    if meanings.is_empty() {
        return None;
    }

    let known = PARTS_OF_SPEECH.iter().find(|(id, _, _)| *id == key);
    let class_name = match known {
        Some((_, name, _)) => Class::from(*name),
        None => Class::Undefined(heading_of(section).map(text_of).unwrap_or_default()),
    };
    let mut class = WordClass::new(
        class_name,
        vec![ClassDefinition { contexts: vec![WordContext { description: None, meanings }] }],
        Vec::new(),
    );
    class.sub_class = known.and_then(|(_, _, sub_class)| sub_class.map(str::to_owned));
    Some(class)
}

fn class_name_of(class: &WordClass) -> String {
    match &class.class_name {
        Class::Undefined(name) => name.clone(),
        other => format!("{other:?}").to_lowercase(),
    }
}

fn list_items(list: ElementRef) -> impl Iterator<Item = ElementRef> {
    child_elements(list).filter(|child| child.value().name() == "li")
}

fn meaning_of(item: ElementRef) -> WordExplanation {
    let explanation = text_without(item, &|element| matches!(element.value().name(), "dl" | "ol"));
    let mut meaning = WordExplanation::new(explanation, examples_of(item));
    meaning.sub_meanings = child_elements(item)
        .filter(|child| child.value().name() == "ol")
        .flat_map(list_items)
        .map(meaning_of)
        .collect();
    meaning
}

fn examples_of(item: ElementRef) -> Vec<WordUsageExample> {
    child_elements(item)
        .filter(|child| child.value().name() == "dl")
        .flat_map(child_elements)
        .filter(|child| child.value().name() == "dd")
        .map(text_of)
        .filter(|text| !text.is_empty())
        .map(|text| match text.split_once(EXAMPLE_SEPARATOR) {
            Some((english, vietnamese)) => WordUsageExample {
                translation: Some(vietnamese.trim().to_owned()),
                ..WordUsageExample::plain(english.trim().to_owned())
            },
            None => WordUsageExample::plain(text),
        })
        .collect()
}

fn nested_section(section: ElementRef, class_name: Option<&str>) -> Option<Section> {
    let key = key_of(section);
    if key == IDIOMS {
        return idiom_section(section, class_name);
    }
    let (_, relation) = RELATIONS.iter().find(|(id, _)| *id == key)?;
    let label = heading_of(section).map(text_of).unwrap_or_default();
    let items = select_all(section, "li")
        .into_iter()
        .map(|item| SectionItem::new(text_of(item), None))
        .filter(|item| !item.text.is_empty())
        .collect::<Vec<_>>();
    (!items.is_empty()).then(|| Section {
        key: Some((*relation).to_owned()),
        label,
        class_name: class_name.map(str::to_owned),
        items,
    })
}

fn idiom_section(section: ElementRef, class_name: Option<&str>) -> Option<Section> {
    let items = child_elements(section)
        .filter(|child| matches!(child.value().name(), "ul" | "ol"))
        .flat_map(list_items)
        .filter_map(idiom_of)
        .collect::<Vec<_>>();
    (!items.is_empty()).then(|| Section {
        key: Some("idiom".to_owned()),
        label: "Thành ngữ".to_owned(),
        class_name: class_name.map(str::to_owned),
        items,
    })
}

fn idiom_of(item: ElementRef) -> Option<SectionItem> {
    let phrase = child_elements(item).find(|child| child.value().name() == "b").map(text_of)?;
    let skip = |element: ElementRef| matches!(element.value().name(), "b" | "dl" | "ol");
    let nested = child_elements(item)
        .filter(|child| child.value().name() == "ol")
        .flat_map(list_items)
        .collect::<Vec<_>>();

    let description = if nested.is_empty() {
        text_without(item, &skip).trim_start_matches(':').trim().to_owned()
    } else {
        let joined = nested
            .iter()
            .map(|entry| text_without(*entry, &|element| matches!(element.value().name(), "dl" | "ol")))
            .map(|text| text.trim_end_matches('.').to_owned())
            .collect::<Vec<_>>()
            .join("; ");
        format!("{joined}.")
    };
    let examples = if nested.is_empty() {
        examples_of(item)
    } else {
        nested.iter().flat_map(|entry| examples_of(*entry)).collect()
    };

    Some(SectionItem {
        description: Some(description).filter(|text| !text.is_empty()),
        examples,
        ..SectionItem::new(phrase, None)
    })
}
