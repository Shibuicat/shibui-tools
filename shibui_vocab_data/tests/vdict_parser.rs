use shibui_vocab_data::scraper::WordDefinition;
use shibui_vocab_data::utils::html_parser::{vdict_parser::VdictHtmlParser, HtmlParser, WordNotFoundError};

fn parse(html: &str) -> anyhow::Result<WordDefinition> {
    VdictHtmlParser.parse(html)
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("tests/fixtures/vdict_{name}.html")).unwrap()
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

fn section<'a>(definition: &'a serde_json::Value, key: &str) -> &'a serde_json::Value {
    definition["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|section| section["key"] == key)
        .unwrap_or_else(|| panic!("no section {key}"))
}

fn texts(section: &serde_json::Value) -> Vec<String> {
    section["items"].as_array().unwrap().iter().map(|i| i["text"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn the_headword_is_the_page_heading() {
    assert_eq!(parse_fixture("advocate")["word"], "advocate");
}

#[test]
fn each_word_type_section_becomes_a_class_in_page_order() {
    assert_eq!(class_names(&parse_fixture("advocate")), vec!["Noun", "Verb"]);
    assert_eq!(class_names(&parse_fixture("hello")), vec!["Exclamation", "Noun", "Verb"]);
}

#[test]
fn the_headline_translation_is_the_meaning_and_the_vietnamese_sentence_is_a_note() {
    let advocate = parse_fixture("advocate");

    let first = &meanings(&advocate, 0)[0];

    assert_eq!(first["explanation"], "người ủng hộ; người chủ trương; người tán thành");
    assert_eq!(
        first["notes"][0],
        "Người công khai ủng hộ một ý tưởng, chính sách hoặc mục tiêu nào đó."
    );
}

#[test]
fn an_example_keeps_the_english_sentence_and_its_vietnamese_translation() {
    let advocate = parse_fixture("advocate");

    let example = &meanings(&advocate, 0)[0]["examples"][0];

    assert_eq!(example["text"], "She is a passionate advocate for animal rights.");
    assert_eq!(example["translation"], "Cô ấy là người ủng hộ nhiệt thành cho quyền động vật.");
}

#[test]
fn field_labels_grammar_labels_and_irregular_forms_are_kept_apart() {
    let advocate = parse_fixture("advocate");
    let bear = parse_fixture("bear");

    assert_eq!(meanings(&advocate, 0)[1]["labels"][0], serde_json::json!({"kind": "field", "text": "pháp luật"}));
    assert_eq!(meanings(&advocate, 1)[0]["labels"][0], serde_json::json!({"kind": "grammar", "text": "ngoại động từ"}));
    assert_eq!(meanings(&bear, 0)[0]["labels"][1]["kind"], "irregular");
}

#[test]
fn the_pronunciations_keep_the_word_type_they_belong_to() {
    let advocate = parse_fixture("advocate");

    let items = section(&advocate, "pronunciation")["items"].as_array().unwrap().clone();

    assert_eq!(items[0], serde_json::json!({"text": "/ˈædvəkət/", "label": "danh từ"}));
    assert_eq!(items[1], serde_json::json!({"text": "/ˈædvəkeɪt/", "label": "động từ"}));
}

#[test]
fn phrases_and_idioms_keep_their_label_and_vietnamese_explanation() {
    let advocate = parse_fixture("advocate");

    let first = &section(&advocate, "idiom")["items"][0];

    assert_eq!(first["text"], "devil's advocate");
    assert_eq!(first["label"], "thành ngữ");
    assert!(first["description"].as_str().unwrap().starts_with("Người cố tình"));
}

#[test]
fn usage_notes_and_synonyms_are_sections() {
    let advocate = parse_fixture("advocate");

    assert_eq!(texts(section(&advocate, "usage-note")).len(), 2);
    assert!(texts(section(&advocate, "synonym")).contains(&"counsel".to_owned()));
}

#[test]
fn site_navigation_groups_are_not_kept() {
    let apple = parse_fixture("apple").to_string();

    assert!(!apple.contains("Từ gần giống"));
    assert!(!apple.contains("Từ chứa"));
    assert!(!apple.contains("Từ có nhắc đến"));
}

#[test]
fn a_vietnamese_adverb_name_is_an_adverb() {
    let names = class_names(&parse_fixture("back"));

    assert!(names.contains(&"Adverb".to_owned()));
    assert!(!names.contains(&"trạng từ".to_owned()));
}

#[test]
fn the_kept_page_drops_ads_and_navigation_and_reads_back_to_the_same_result() {
    let parsed = parse(&fixture("bear")).unwrap();
    let kept = parsed.extracted_html.clone().unwrap();

    assert!(kept.len() < fixture("bear").len() / 2);
    assert!(!kept.contains("adsbygoogle"));
    assert!(!kept.contains("<script"));
    assert_eq!(serde_json::to_value(parse(&kept).unwrap()).unwrap(), serde_json::to_value(&parsed).unwrap());
}

#[test]
fn a_word_page_without_a_definition_is_not_found() {
    let error = parse(&fixture("zzzzqx")).unwrap_err();

    assert!(error.downcast_ref::<WordNotFoundError>().is_some());
}
