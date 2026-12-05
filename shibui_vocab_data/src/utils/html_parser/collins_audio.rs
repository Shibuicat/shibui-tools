use scraper::ElementRef;

use super::html_dom::{select_all, select_first};
use crate::scraper::Region;

const SOUND: &str = ".hwd_sound[data-src-mp3]";
const SITE_SOUNDS: &str = "https://www.collinsdictionary.com/sounds/";
const STORED_SOUNDS: &str = "https://s3.us-east-1.amazonaws.com/com.idmgroup.hcd.media/sounds/";

pub struct Sound {
    pub region: Region,
    pub link: String,
}

pub fn sounds_of(block: ElementRef) -> Vec<Sound> {
    select_all(block, SOUND).into_iter().filter_map(sound).collect()
}

pub fn audio_of(block: ElementRef) -> Option<String> {
    select_first(block, SOUND).and_then(link_of)
}

fn sound(element: ElementRef) -> Option<Sound> {
    let english = element.value().attr("data-lang").is_none_or(|lang| lang.starts_with("en"));
    let link = link_of(element).filter(|_| english)?;
    Some(Sound { region: region_of(&link), link })
}

fn link_of(element: ElementRef) -> Option<String> {
    element.value().attr("data-src-mp3").map(|link| match link.strip_prefix(SITE_SOUNDS) {
        Some(path) => format!("{STORED_SOUNDS}{path}"),
        None => link.to_owned(),
    })
}

fn region_of(link: &str) -> Region {
    let file = link.rsplit('/').next().unwrap_or_default().to_ascii_lowercase();
    if file.starts_with("en_us") || file.starts_with("en-us") {
        Region::US
    } else {
        Region::UK
    }
}
