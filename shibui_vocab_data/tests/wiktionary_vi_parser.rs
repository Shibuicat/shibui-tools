use shibui_vocab_data::scraper::WordDefinition;
use shibui_vocab_data::utils::html_parser::{
    wiktionary_vi_parser::WiktionaryViHtmlParser, HtmlParser, WordNotFoundError,
};

fn parse(html: &str) -> anyhow::Result<WordDefinition> {
    WiktionaryViHtmlParser.parse(html)
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("tests/fixtures/wiktionary_vi_{name}.html")).unwrap()
}

fn parse_fixture(name: &str) -> serde_json::Value {
    serde_json::to_value(parse(&fixture(name)).unwrap()).unwrap()
}

fn classes(definition: &serde_json::Value) -> Vec<(String, Option<String>)> {
    definition["classes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|class| {
            (
                class["className"].as_str().unwrap().to_owned(),
                class.get("subClass").and_then(|sub| sub.as_str()).map(str::to_owned),
            )
        })
        .collect()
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

fn section<'a>(definition: &'a serde_json::Value, key: &str, class: Option<&str>) -> &'a serde_json::Value {
    definition["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|section| section["key"] == key && section.get("className").and_then(|c| c.as_str()) == class)
        .unwrap_or_else(|| panic!("no section {key} for {class:?}"))
}

#[test]
fn headword_comes_from_the_english_section() {
    assert_eq!(parse_fixture("advocate")["word"], "advocate");
}

#[test]
fn every_part_of_speech_becomes_a_class_in_page_order() {
    assert_eq!(
        classes(&parse_fixture("advocate")),
        vec![("Noun".to_owned(), None), ("Verb".to_owned(), Some("Ngoại động từ".to_owned()))]
    );
    assert_eq!(
        classes(&parse_fixture("back")),
        vec![
            ("Noun".to_owned(), None),
            ("Adjective".to_owned(), None),
            ("Adverb".to_owned(), None),
            ("Verb".to_owned(), Some("Ngoại động từ".to_owned())),
            ("Verb".to_owned(), Some("Nội động từ".to_owned())),
        ]
    );
}

#[test]
fn an_interjection_is_an_exclamation() {
    assert_eq!(classes(&parse_fixture("hello"))[0].0, "Exclamation");
}

#[test]
fn meanings_are_the_vietnamese_text_of_each_list_item() {
    let advocate = parse_fixture("advocate");

    let texts = meanings(&advocate, 0).iter().map(|m| m["explanation"].as_str().unwrap().to_owned()).collect::<Vec<_>>();

    assert_eq!(texts.len(), 2);
    assert_eq!(texts[0], "Người biện hộ, người bào chữa, người bênh vực; luật sư, thầy cãi.");
    assert_eq!(texts[1], "Người chủ trương; người tán thành, người ủng hộ.");
}

#[test]
fn an_example_keeps_the_english_sentence_and_its_vietnamese_translation() {
    let advocate = parse_fixture("advocate");

    let examples = meanings(&advocate, 0)[1]["examples"].as_array().unwrap().clone();

    assert_eq!(examples[0]["text"], "an advocate of peace");
    assert_eq!(examples[0]["translation"], "người chủ trương hoà bình");
    assert_eq!(examples[1]["text"], "the advocates of socialism");
}

#[test]
fn a_meaning_without_examples_has_none() {
    assert!(meanings(&parse_fixture("advocate"), 0)[0]["examples"].as_array().unwrap().is_empty());
}

#[test]
fn the_ipa_is_kept_once_in_a_pronunciation_section() {
    let hope = parse_fixture("hope");

    let items = section(&hope, "pronunciation", None)["items"].as_array().unwrap().clone();

    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["text"], "/ˈhoʊp/");
}

#[test]
fn idioms_become_a_section_of_the_class_they_sit_under() {
    let hope = parse_fixture("hope");

    let idioms = section(&hope, "idiom", Some("noun"))["items"].as_array().unwrap().clone();

    assert_eq!(idioms.len(), 3);
    assert_eq!(idioms[0]["text"], "to give up (resign) all hope");
    assert_eq!(idioms[0]["description"], "Từ bỏ mọi hy vọng.");
}

#[test]
fn an_idiom_with_a_numbered_list_joins_the_meanings_and_keeps_the_examples() {
    let bear = parse_fixture("bear");

    let first = &section(&bear, "idiom", Some("verb"))["items"][0];

    assert_eq!(first["text"], "to bear away");
    assert_eq!(first["description"], "Mang đi, cuốn đi, lôi đi; Đi xa, đi sang hướng khác.");
    assert_eq!(first["examples"][0]["text"], "to bear away the prize");
    assert_eq!(first["examples"][0]["translation"], "giật giải, đoạt giải, chiếm giải");
}

#[test]
fn synonyms_and_antonyms_are_sections_of_their_class() {
    let hello = parse_fixture("hello");

    assert!(!section(&hello, "synonym", Some("exclamation"))["items"].as_array().unwrap().is_empty());
    assert!(!section(&hello, "antonym", Some("exclamation"))["items"].as_array().unwrap().is_empty());
}

#[test]
fn the_etymology_is_kept() {
    let hello = parse_fixture("hello");

    assert!(!section(&hello, "etymology", None)["items"].as_array().unwrap().is_empty());
}

#[test]
fn the_conjugation_table_and_the_references_are_not_meanings() {
    let hope = parse_fixture("hope");

    let all = meanings(&hope, 1);

    assert_eq!(all.len(), 1);
    assert!(!hope.to_string().contains("Hồ Ngọc Đức"));
}

#[test]
fn the_kept_page_is_only_the_english_section_and_reads_back_to_the_same_result() {
    let parsed = parse(&fixture("bear")).unwrap();
    let kept = parsed.extracted_html.clone().unwrap();

    assert!(kept.len() < fixture("bear").len());
    assert!(!kept.contains("Tiếng_Pháp"));
    assert_eq!(serde_json::to_value(parse(&kept).unwrap()).unwrap(), serde_json::to_value(&parsed).unwrap());
}

#[test]
fn a_page_with_no_english_section_is_not_found() {
    let html = r#"<html><body><section><h2 id="Tiếng_Pháp">Tiếng Pháp</h2></section></body></html>"#;

    let error = parse(html).unwrap_err();

    assert!(error.downcast_ref::<WordNotFoundError>().is_some());
}

#[test]
fn an_english_section_without_a_meaning_is_not_found() {
    let html = r#"<html><body><section><h2 id="Tiếng_Anh">Tiếng Anh</h2><section><h3 id="Danh_từ">Danh từ</h3><p><b>x</b></p></section></section></body></html>"#;

    let error = parse(html).unwrap_err();

    assert!(error.downcast_ref::<WordNotFoundError>().is_some());
}

#[test]
fn the_modern_entry_layout_reads_its_headword_from_the_headword_line() {
    assert_eq!(parse_fixture("different")["word"], "different");
    assert_eq!(parse_fixture("apple")["word"], "apple");
    assert_eq!(parse_fixture("accede")["word"], "accede");
}

#[test]
fn the_modern_entry_layout_keeps_meanings_and_translated_examples() {
    let different = parse_fixture("different");

    let all = meanings(&different, 0);

    assert_eq!(classes(&different), vec![("Adjective".to_owned(), None)]);
    assert_eq!(all[0]["explanation"], "Khác, khác biệt, khác nhau.");
    assert_eq!(all[0]["examples"][0]["text"], "to be different from (to, than)...");
    assert_eq!(all[0]["examples"][0]["translation"], "khác nhau với...");
}

#[test]
fn modern_ipa_is_read_from_plain_spans_with_the_accent_as_its_label() {
    let different = parse_fixture("different");

    let items = section(&different, "pronunciation", None)["items"].as_array().unwrap().clone();

    assert!(items.iter().any(|item| item["text"] == "/ˈdɪfəɹ(ə)nt/"));
    assert!(items.iter().all(|item| item["text"].as_str().unwrap().starts_with('/') || item["text"].as_str().unwrap().starts_with('[')));
    assert!(items.iter().any(|item| item["label"].as_str().is_some_and(|label| label.contains("phát âm"))));
}

#[test]
fn modern_relation_headings_become_sections_of_their_class() {
    let apple = parse_fixture("apple");
    let accede = parse_fixture("accede");

    assert!(!section(&apple, "hypernym", Some("noun"))["items"].as_array().unwrap().is_empty());
    assert!(!section(&apple, "hyponym", Some("noun"))["items"].as_array().unwrap().is_empty());
    assert!(!section(&apple, "derived", Some("noun"))["items"].as_array().unwrap().is_empty());
    assert!(!section(&accede, "related", Some("verb"))["items"].as_array().unwrap().is_empty());
    assert!(!section(&accede, "anagram", None)["items"].as_array().unwrap().is_empty());
}

#[test]
fn a_headword_inside_an_inline_inflection_span_is_found() {
    let quixotic = parse_fixture("quixotic");

    assert_eq!(quixotic["word"], "quixotic");
    assert_eq!(meanings(&quixotic, 0)[0]["explanation"], "Hào hiệp viển vông, như Đông-ki-sốt.");
}

#[test]
fn a_capitalised_headword_is_read_as_it_is_written_on_the_page() {
    let saturday = parse_fixture("saturday");

    assert_eq!(saturday["word"], "Saturday");
    assert!(!meanings(&saturday, 0).is_empty());
}

#[test]
fn headword_falls_back_to_the_requested_word_when_the_entry_has_no_headword_line() {
    let html = fixture("crime");
    assert_eq!(parse(&html).unwrap().word, "");

    let definition = serde_json::to_value(WiktionaryViHtmlParser.parse_for("crime", &html).unwrap()).unwrap();

    assert_eq!(definition["word"], "crime");
    assert!(!meanings(&definition, 0).is_empty());
}

#[test]
fn headword_line_wins_over_the_requested_word() {
    let html = fixture("advocate");

    assert_eq!(WiktionaryViHtmlParser.parse_for("anything", &html).unwrap().word, "advocate");
}
