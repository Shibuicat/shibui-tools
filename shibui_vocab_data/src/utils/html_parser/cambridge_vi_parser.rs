use anyhow::bail;
use scraper::{ElementRef, Html};

use super::cambridge_sections::{merge, sections_of};
use super::cambridge_senses::definitions_of;
use super::cambridge_terms::non_empty_text;
use super::html_dom::{select_all, select_first};
use super::{HtmlParser, WordNotFoundError};
use crate::scraper::{Class, Section, SectionItem, WordClass, WordDefinition};

const UNKNOWN_CLASS: &str = "unknown";

#[derive(Clone)]
pub struct CambridgeViHtmlParser;

impl HtmlParser for CambridgeViHtmlParser {
    type Output = WordDefinition;

    fn parse(&self, html_content: &str) -> anyhow::Result<Self::Output> {
        let document = Html::parse_document(html_content);
        let root = document.root_element();
        let Some(entry) = select_first(root, "div.entry-body") else {
            bail!(WordNotFoundError);
        };

        let blocks = select_all(entry, "div.di-head")
            .into_iter()
            .filter_map(|head| Some((head, next_body(head)?)))
            .collect::<Vec<_>>();
        let classes = blocks
            .iter()
            .map(|(head, body)| class_of(*head, *body))
            .filter(|class| class.definitions.iter().any(|definition| !definition.contexts.is_empty()))
            .collect::<Vec<_>>();
        let sections = pronunciation_section(&blocks)
            .into_iter()
            .chain(merge(
                blocks
                    .iter()
                    .flat_map(|(head, body)| sections_of(*body, &class_name_of(*head).to_lowercase()))
                    .collect(),
            ))
            .collect();

        let definition = WordDefinition {
            extracted_html: Some(entry.html()),
            ..WordDefinition::new(word_of(&blocks), classes, sections)
        };
        if !definition.has_meanings() {
            bail!(WordNotFoundError);
        }
        Ok(definition)
    }
}

fn next_body(head: ElementRef) -> Option<ElementRef> {
    head.next_siblings()
        .filter_map(ElementRef::wrap)
        .find(|sibling| sibling.value().classes().any(|class| class == "di-body"))
}

fn word_of(blocks: &[(ElementRef, ElementRef)]) -> String {
    blocks
        .iter()
        .find_map(|(head, _)| non_empty_text(select_first(*head, ".di-title")))
        .unwrap_or_default()
}

fn pronunciation_section(blocks: &[(ElementRef, ElementRef)]) -> Option<Section> {
    let items = blocks
        .iter()
        .filter_map(|(head, _)| {
            let ipa = non_empty_text(select_first(*head, "span.ipa"))?;
            Some(SectionItem {
                label: Some(class_name_of(*head)),
                ..SectionItem::new(format!("/{ipa}/"), None)
            })
        })
        .fold(Vec::new(), |mut unique: Vec<SectionItem>, item| {
            if !unique.iter().any(|known| known.text == item.text && known.label == item.label) {
                unique.push(item);
            }
            unique
        });
    (!items.is_empty()).then(|| Section {
        key: Some("pronunciation".to_owned()),
        label: "Phát âm".to_owned(),
        class_name: None,
        items,
    })
}

fn class_name_of(head: ElementRef) -> String {
    non_empty_text(select_first(head, "span.pos")).unwrap_or_else(|| UNKNOWN_CLASS.to_owned())
}

fn class_of(head: ElementRef, body: ElementRef) -> WordClass {
    let mut class = WordClass::new(
        Class::from(class_name_of(head).as_str()),
        definitions_of(body),
        Vec::new(),
    );
    class.grammar = non_empty_text(select_first(head, "span.gram"));
    class
}
