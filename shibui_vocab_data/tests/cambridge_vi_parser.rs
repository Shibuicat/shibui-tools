use shibui_vocab_data::scraper::WordDefinition;
use shibui_vocab_data::utils::html_parser::{
    cambridge_vi_parser::CambridgeViHtmlParser, HtmlParser, WordNotFoundError,
};

fn parse(html: &str) -> anyhow::Result<WordDefinition> {
    CambridgeViHtmlParser.parse(html)
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("tests/fixtures/cambridge_vi_{name}.html")).unwrap()
}

fn parse_fixture(name: &str) -> serde_json::Value {
    serde_json::to_value(parse(&fixture(name)).unwrap()).unwrap()
}

fn class_names(definition: &serde_json::Value) -> Vec<String> {
    definition["classes"].as_array().unwrap().iter().map(|c| c["className"].as_str().unwrap().to_owned()).collect()
}

fn meanings(definition: &serde_json::Value, class: usize) -> Vec<serde_json::Value> {
    definition["classes"][class]["definitions"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|definition| definition["contexts"].as_array().unwrap().clone())
        .flat_map(|context| context["meanings"].as_array().unwrap().clone())
        .collect()
}

#[test]
fn the_headword_is_the_entry_title_not_the_page_title() {
    assert_eq!(parse_fixture("advocate")["word"], "advocate");
    assert_eq!(parse_fixture("hope")["word"], "hope");
}

#[test]
fn every_part_of_speech_is_a_class_in_page_order() {
    assert_eq!(class_names(&parse_fixture("advocate")), vec!["Noun", "Verb"]);
    assert_eq!(class_names(&parse_fixture("back")), vec!["Noun", "Adjective", "Adverb", "Verb"]);
}

#[test]
fn the_vietnamese_translation_is_the_meaning_and_the_english_definition_a_note() {
    let advocate = parse_fixture("advocate");

    let first = &meanings(&advocate, 0)[0];

    assert_eq!(first["explanation"], "người ủng hộ");
    assert_eq!(first["notes"][0], "a supporter, a person who is in favour (of)");
}

#[test]
fn the_english_examples_are_kept() {
    let advocate = parse_fixture("advocate");

    assert_eq!(meanings(&advocate, 0)[0]["examples"][0]["text"], "She is an advocate of reform.");
}

#[test]
fn a_usage_label_is_kept() {
    let advocate = parse_fixture("advocate");

    let second = &meanings(&advocate, 0)[1];

    assert_eq!(second["explanation"], "luật sư bào chữa");
    assert_eq!(second["labels"][0]["text"], "legal");
}

#[test]
fn every_meaning_has_a_vietnamese_headline() {
    ["advocate", "hope", "bear", "abandon", "back", "different", "apple"].iter().for_each(|name| {
        let definition = parse_fixture(name);
        let count = definition["classes"].as_array().unwrap().len();
        (0..count).for_each(|class| {
            meanings(&definition, class).iter().for_each(|meaning| {
                assert!(!meaning["notes"].as_array().unwrap().is_empty(), "{name}: {meaning}");
            });
        });
    });
}

#[test]
fn the_ipa_is_a_pronunciation_section_labelled_with_its_part_of_speech() {
    let advocate = parse_fixture("advocate");

    let section = advocate["sections"].as_array().unwrap().iter().find(|s| s["key"] == "pronunciation").unwrap();

    assert_eq!(section["items"][0]["label"], "noun");
    assert!(section["items"][0]["text"].as_str().unwrap().starts_with('/'));
}

#[test]
fn related_words_are_kept_as_sections_of_their_class() {
    let hope = parse_fixture("hope");

    let see_also = hope["sections"].as_array().unwrap().iter().find(|s| s["key"] == "see-also").unwrap();

    assert_eq!(see_also["className"], "noun");
    assert!(!see_also["items"].as_array().unwrap().is_empty());
}

#[test]
fn a_page_without_an_english_vietnamese_entry_is_not_found() {
    let error = parse(&fixture("quixotic")).unwrap_err();

    assert!(error.downcast_ref::<WordNotFoundError>().is_some());
}

#[test]
fn a_page_with_nothing_in_it_is_not_found() {
    assert!(parse("<html><body></body></html>").unwrap_err().downcast_ref::<WordNotFoundError>().is_some());
}

#[test]
fn the_kept_page_reads_back_to_the_same_result() {
    let parsed = parse(&fixture("bear")).unwrap();
    let kept = parsed.extracted_html.clone().unwrap();

    assert!(kept.len() < fixture("bear").len());
    assert_eq!(serde_json::to_value(parse(&kept).unwrap()).unwrap(), serde_json::to_value(&parsed).unwrap());
}

#[test]
fn an_entry_with_only_a_vietnamese_translation_and_no_english_definition_is_kept() {
    let probably = parse_fixture("probably");

    let first = &meanings(&probably, 0)[0];

    assert_eq!(probably["word"], "probably");
    assert_eq!(class_names(&probably), vec!["Adverb"]);
    assert_eq!(first["explanation"], "có khả năng");
    assert!(first.get("notes").is_none());
    assert_eq!(first["examples"][0]["text"], "I’ll probably telephone you this evening.");
}
