use shibui_vocab_data::scraper::WordDefinition;
use shibui_vocab_data::utils::html_parser::{
    wiktionary_parser::WiktionaryHtmlParser, HtmlParser, WordNotFoundError,
};

fn parse(html: &str) -> anyhow::Result<WordDefinition> {
    WiktionaryHtmlParser.parse(html)
}

fn parse_fixture(name: &str) -> serde_json::Value {
    let html = std::fs::read_to_string(format!("tests/fixtures/wiktionary_{name}.html")).unwrap();
    serde_json::to_value(parse(&html).unwrap()).unwrap()
}

fn class_names(definition: &serde_json::Value) -> Vec<String> {
    let groups = definition["groups"].as_array().cloned().unwrap_or_default();
    std::iter::once(definition["classes"].clone())
        .chain(groups.into_iter().map(|group| group["classes"].clone()))
        .flat_map(|classes| classes.as_array().unwrap().clone())
        .map(|class| class["className"].as_str().unwrap().to_owned())
        .collect()
}

fn section<'a>(definition: &'a serde_json::Value, key: &str, class: Option<&str>) -> &'a serde_json::Value {
    definition["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|section| {
            section["key"] == key && section.get("className").and_then(|c| c.as_str()) == class
        })
        .unwrap_or_else(|| panic!("no section {key} for {class:?}"))
}

fn item_texts(section: &serde_json::Value) -> Vec<String> {
    section["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["text"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn headword_is_read_from_the_english_section() {
    assert_eq!(parse_fixture("abandon")["word"], "abandon");
}

#[test]
fn every_part_of_speech_of_every_etymology_becomes_a_class_in_page_order() {
    assert_eq!(class_names(&parse_fixture("abandon")), vec!["Verb", "Noun"]);
    assert_eq!(class_names(&parse_fixture("beautiful")), vec!["Adjective", "Noun"]);
}

#[test]
fn a_page_without_etymology_headings_still_gives_its_classes() {
    assert_eq!(class_names(&parse_fixture("although")), vec!["conjunction"]);
}

#[test]
fn plain_senses_share_one_context_without_a_description() {
    let definition = parse_fixture("abandon");
    let context = &definition["classes"][0]["definitions"][0]["contexts"][0];

    assert!(context["description"].is_null());
    let meanings = context["meanings"].as_array().unwrap();
    assert!(meanings.len() >= 3);
    assert!(meanings[0]["explanation"]
        .as_str()
        .unwrap()
        .starts_with("To give up or relinquish control of"));
    assert_eq!(meanings[0]["labels"][0]["kind"], "usage");
    assert_eq!(meanings[0]["labels"][0]["text"], "transitive");
}

#[test]
fn the_headword_line_gives_the_inflected_forms_with_their_labels() {
    let definition = parse_fixture("abandon");

    let forms = definition["classes"][0]["forms"].as_array().unwrap();
    assert_eq!(forms[0]["label"], "third-person singular simple present");
    assert_eq!(forms[0]["text"], "abandons");
    assert_eq!(forms[2]["text"], "abandoned");
}

#[test]
fn countable_and_uncountable_tags_become_the_class_grammar() {
    let definition = parse_fixture("fish");

    assert_eq!(definition["classes"][0]["grammar"], "countable and uncountable");
    assert_eq!(definition["classes"][0]["forms"][1]["label"], "plural");
}

#[test]
fn the_second_and_later_etymologies_become_numbered_groups() {
    let definition = parse_fixture("abandon");

    let group = &definition["groups"][0];
    assert_eq!(group["key"], "etymology-2");
    assert_eq!(group["kind"], "etymology");
    assert_eq!(group["label"], "Etymology 2");
    assert_eq!(group["classes"][0]["className"], "Noun");
}

#[test]
fn definition_text_leaves_out_citations_references_and_dates() {
    let definition = parse_fixture("abandon");
    let explanation = definition["classes"][0]["definitions"][0]["contexts"][0]["meanings"][0]["explanation"]
        .as_str()
        .unwrap();

    assert!(!explanation.contains("First attested"));
    assert!(!explanation.contains("Macaulay"));
    assert!(!explanation.contains("[1]"));
}

#[test]
fn usage_examples_are_collected_and_quotations_are_not() {
    let definition = parse_fixture("abandon");
    let meanings = definition["classes"][0]["definitions"][0]["contexts"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|context| context["meanings"].as_array().unwrap().iter())
        .collect::<Vec<_>>();
    let examples = meanings
        .iter()
        .flat_map(|meaning| meaning["examples"].as_array().unwrap().iter())
        .map(|example| example["text"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();

    assert!(examples.iter().all(|example| !example.contains("Macaulay")));
    assert!(!meanings.is_empty());
}

#[test]
fn a_sense_with_sub_senses_becomes_a_context_described_by_the_parent() {
    let definition = parse_fixture("fish");
    let contexts = definition["classes"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|class| class["definitions"][0]["contexts"].as_array().unwrap().iter())
        .collect::<Vec<_>>();

    let described = contexts
        .iter()
        .find(|context| context["description"].is_string())
        .unwrap();
    assert!(described["description"].as_str().unwrap().contains("Any animal"));
    assert!(!described["meanings"].as_array().unwrap().is_empty());
}

#[test]
fn pronunciation_gives_uk_and_us_with_ipa_and_audio_path() {
    let definition = parse_fixture("beautiful");
    let pronunciations = definition["classes"][0]["pronunciations"].as_array().unwrap();

    assert_eq!(pronunciations[0]["region"], "UK");
    assert_eq!(pronunciations[0]["ipa"], "/ˈbjuːtɪ.fəl/");
    assert_eq!(
        pronunciations[0]["link"],
        "/wikipedia/commons/transcoded/e/ea/En-uk-beautiful.ogg/En-uk-beautiful.ogg.mp3"
    );
    assert_eq!(pronunciations[1]["region"], "US");
    assert!(pronunciations[1]["link"].as_str().unwrap().ends_with("En-us-beautiful.ogg.mp3"));
}

#[test]
fn every_class_of_the_page_gets_the_page_pronunciation() {
    let definition = parse_fixture("beautiful");

    assert_eq!(
        definition["classes"][0]["pronunciations"],
        definition["classes"][1]["pronunciations"]
    );
}

#[test]
fn relation_lists_are_sections_of_their_class() {
    let definition = parse_fixture("beautiful");

    let synonyms = section(&definition, "synonym", Some("adjective"));
    assert_eq!(synonyms["label"], "Synonyms");
    assert!(item_texts(synonyms).iter().any(|text| text == "attractive"));
    assert!(!item_texts(section(&definition, "antonym", Some("adjective"))).is_empty());
    assert!(!item_texts(section(&definition, "derived", Some("adjective"))).is_empty());
}

#[test]
fn etymology_text_is_a_section_without_class() {
    let definition = parse_fixture("beautiful");
    let etymology = section(&definition, "etymology", None);

    assert!(item_texts(etymology)[0].starts_with("From "));
}

#[test]
fn each_numbered_etymology_is_its_own_section() {
    let definition = parse_fixture("abandon");
    let groups = definition["groups"].as_array().cloned().unwrap_or_default();
    let labels = std::iter::once(definition["sections"].clone())
        .chain(groups.into_iter().map(|group| group["sections"].clone()))
        .flat_map(|sections| sections.as_array().unwrap().clone())
        .filter(|section| section["key"] == "etymology")
        .map(|section| section["label"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();

    assert_eq!(labels, vec!["Etymology 1", "Etymology 2"]);
}

#[test]
fn a_list_line_with_several_words_gives_one_item_per_word() {
    let definition = parse_fixture("beautiful");
    let texts = item_texts(section(&definition, "synonym", Some("adjective")));

    assert!(texts.contains(&"beauteous".to_owned()));
    assert!(texts.contains(&"attractive".to_owned()));
    assert!(texts.iter().all(|text| !text.contains(',')));
}

#[test]
fn list_items_keep_the_word_link() {
    let definition = parse_fixture("beautiful");
    let synonyms = section(&definition, "synonym", Some("adjective"));

    assert!(synonyms["items"].as_array().unwrap().iter().any(|item| item["link"] == "good-looking"));
}

#[test]
fn skipped_headings_do_not_become_sections() {
    let definition = parse_fixture("abandon");
    let labels = definition["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|section| section["label"].as_str().unwrap().to_owned())
        .collect::<Vec<_>>();

    assert!(!labels.contains(&"References".to_owned()));
    assert!(!labels.contains(&"Translations".to_owned()));
}

#[test]
fn a_page_without_an_english_section_is_not_found() {
    let error = parse("<section><h2 id=\"French\">French</h2><p>mot</p></section>").unwrap_err();

    assert!(error.downcast_ref::<WordNotFoundError>().is_some());
}

#[test]
fn an_english_section_without_definitions_is_not_found() {
    let error = parse("<section><h2 id=\"English\">English</h2><section><h3 id=\"Noun\">Noun</h3><ol></ol></section></section>").unwrap_err();

    assert!(error.downcast_ref::<WordNotFoundError>().is_some());
}

#[test]
fn the_kept_fragment_is_the_english_section_without_markup_noise() {
    let html = std::fs::read_to_string("tests/fixtures/wiktionary_beautiful.html").unwrap();
    let definition = parse(&html).unwrap();
    let fragment = definition.extracted_html.unwrap();

    assert!(fragment.starts_with("<section"));
    assert!(fragment.contains("id=\"Adjective\""));
    assert!(!fragment.contains("data-mw"));
    assert!(!fragment.contains("<script"));
    assert!(fragment.len() < html.len() + 1000);
}

#[test]
fn the_kept_fragment_parses_to_the_same_definition() {
    let html = std::fs::read_to_string("tests/fixtures/wiktionary_fish.html").unwrap();
    let first = parse(&html).unwrap();
    let again = parse(&first.extracted_html.clone().unwrap()).unwrap();

    assert_eq!(serde_json::to_value(&first).unwrap(), serde_json::to_value(&again).unwrap());
}

#[test]
fn empty_list_items_and_the_colon_after_a_usage_label_do_not_reach_the_meanings() {
    let html = r#"<html><body><section><h2 id="English">English</h2><section><h3 id="Noun">Noun</h3>
        <p><span class="headword-line"><strong class="headword">act</strong></span></p>
        <ol><li class="mw-empty-elt"></li>
        <li><span class="usage-label-sense"><span class="ib-content">transitive</span></span> : To take action.</li></ol>
        </section></section></body></html>"#;

    let definition = serde_json::to_value(parse(html).unwrap()).unwrap();

    let meanings = definition["classes"][0]["definitions"][0]["contexts"][0]["meanings"].as_array().unwrap();
    assert_eq!(meanings.len(), 1);
    assert_eq!(meanings[0]["explanation"], "To take action.");
}

fn pronounced(lines: &str) -> serde_json::Value {
    let html = format!(
        r#"<html><body><section><h2 id="English">English</h2>
        <section><h3 id="Pronunciation">Pronunciation</h3><ul>{lines}</ul></section>
        <section><h3 id="Noun">Noun</h3><p><span class="headword-line"><strong class="headword">act</strong></span></p>
        <ol><li>To take action.</li></ol></section></section></body></html>"#
    );
    serde_json::to_value(parse(&html).unwrap()).unwrap()["classes"][0]["pronunciations"].clone()
}

fn audio_line(label: &str, file: &str) -> String {
    format!(
        r#"<li>Audio (<span class="usage-label-accent">{label}</span>):<table><tbody><tr><td><audio><source src="//upload.wikimedia.org/commons/{file}.mp3" type="audio/mpeg"></audio></td></tr></tbody></table></li>"#
    )
}

fn regions_and_links(pronunciations: &serde_json::Value) -> Vec<(String, String)> {
    pronunciations
        .as_array()
        .unwrap()
        .iter()
        .map(|one| (one["region"].as_str().unwrap().to_owned(), one["link"].as_str().unwrap().to_owned()))
        .collect()
}

fn pair(region: &str, file: &str) -> (String, String) {
    (region.to_owned(), format!("/commons/{file}.mp3"))
}

#[test]
fn an_english_place_counts_as_uk_and_an_american_place_as_us() {
    let england = pronounced(&audio_line("Southern England", "south"));
    let new_england = pronounced(&audio_line("New England", "boston"));
    let california = pronounced(&audio_line("Northern California", "norcal"));

    assert_eq!(regions_and_links(&england), vec![pair("UK", "south")]);
    assert_eq!(regions_and_links(&new_england), vec![pair("US", "boston")]);
    assert_eq!(regions_and_links(&california), vec![pair("US", "norcal")]);
}

#[test]
fn a_uk_or_us_line_wins_over_an_earlier_regional_one() {
    let lines = [
        audio_line("Southern England", "south"),
        audio_line("California", "cal"),
        audio_line("Received Pronunciation", "rp"),
        audio_line("General American", "ga"),
    ]
    .concat();

    assert_eq!(regions_and_links(&pronounced(&lines)), vec![pair("UK", "rp"), pair("US", "ga")]);
}

#[test]
fn a_nested_line_uses_its_own_label_or_the_one_above_it() {
    let canada = audio_line("Canada", "ca");
    let american = audio_line("US", "us");
    let unlabelled = r#"<li><audio><source src="//upload.wikimedia.org/commons/rp.mp3" type="audio/mpeg"></audio></li>"#;
    let lines = format!(
        r#"<li><span class="usage-label-accent">Received Pronunciation</span><ul>{unlabelled}</ul></li><li>Rhymes<ul>{canada}{american}</ul></li>"#
    );

    assert_eq!(regions_and_links(&pronounced(&lines)), vec![pair("UK", "rp"), pair("US", "us")]);
}

#[test]
fn another_accent_gives_no_pronunciation() {
    assert!(pronounced(&audio_line("Australia", "au")).as_array().map_or(true, |all| all.is_empty()));
}

#[test]
fn a_rhyme_is_not_read_as_the_pronunciation() {
    let lines = r#"<li>Rhymes: <span class="IPA">-ækt</span></li><li><span class="IPA">/ækt/</span></li>"#;

    assert_eq!(pronounced(lines)[0]["ipa"], "/ækt/");
}
