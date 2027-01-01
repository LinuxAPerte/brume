//! What Brume keeps of an article: texts and links, checked here because a page wrote them.

use serde::{Deserialize, Serialize};
use url::Url;

/// What somebody reads in a minute.
const WORDS_A_MINUTE: usize = 230;

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Article {
    title: String,
    author: String,
    site: String,
    language: String,
    is_right_to_left: bool,
    #[serde(skip_deserializing)]
    minutes: usize,
    blocks: Vec<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Title,
    Subtitle,
    Text,
    Item,
    Quote,
    Code,
    Caption,
    Picture,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Block {
    kind: Kind,
    /// Of an item in a list.
    number: Option<u32>,
    runs: Vec<Run>,
    /// Of a picture. The interface asks Brume, never a site.
    #[serde(skip_serializing)]
    address: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    /// Where it was in the page, which names its picture.
    #[serde(skip_deserializing)]
    place: usize,
    /// The place of a picture is kept until it comes.
    #[serde(skip_deserializing)]
    is_here: bool,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
struct Run {
    text: String,
    link: Option<String>,
    is_bold: bool,
    is_slanted: bool,
}

impl Article {
    /// `None` when there is nothing to read.
    pub fn check(mut self) -> Option<Self> {
        let is_web = |link: &String| {
            Url::parse(link).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
        };
        let mut words = 0;
        for (place, block) in self.blocks.iter_mut().enumerate() {
            block.place = place;
            for run in &mut block.runs {
                words += run.text.split_whitespace().count();
                run.link = run.link.take().filter(is_web);
            }
        }
        self.minutes = words.div_ceil(WORDS_A_MINUTE);
        (words > 0).then_some(self)
    }

    /// The place and the address of each picture.
    pub fn pictures(&self) -> (Vec<usize>, Vec<String>) {
        let addressed = |block: &Block| Some((block.place, block.address.clone()?));
        self.blocks.iter().filter_map(addressed).unzip()
    }

    /// The places that wait for the other pictures close.
    pub fn show_pictures(&mut self, came: &[usize]) {
        self.blocks.retain_mut(|block| {
            block.is_here = came.contains(&block.place);
            block.kind != Kind::Picture || block.is_here
        });
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn article(blocks: Value) -> Option<Article> {
        let article: Article = serde_json::from_value(json!({ "blocks": blocks })).unwrap();
        article.check()
    }

    #[test]
    fn only_links_of_the_web_stay() {
        let link = |link: &str| json!({ "text": "a", "link": link });
        let runs = [
            "https://a.example/",
            "javascript:alert(1)",
            "file:///C:/",
            "brume://interface/",
            "data:text/html,a",
        ]
        .map(link);
        let article = article(json!([{ "kind": "text", "runs": runs }])).unwrap();
        let links: Vec<_> = article.blocks[0]
            .runs
            .iter()
            .map(|run| run.link.as_deref())
            .collect();
        assert_eq!(links, [Some("https://a.example/"), None, None, None, None]);
    }

    #[test]
    fn a_picture_that_does_not_come_leaves_no_hole() {
        let picture = json!({ "kind": "picture", "runs": [], "width": 800, "height": 400 });
        let text = json!({ "kind": "text", "runs": [{ "text": "word ".repeat(231) }] });
        let mut article = article(json!([picture, text, picture])).unwrap();
        assert_eq!(article.minutes, 2);
        article.show_pictures(&[2]);
        let left: Vec<_> = article
            .blocks
            .iter()
            .map(|block| (block.place, block.is_here))
            .collect();
        assert_eq!(left, [(1, false), (2, true)]);
    }

    #[test]
    fn an_article_without_a_word_is_none() {
        assert!(article(json!([{ "kind": "text", "runs": [{ "text": " \n" }] }])).is_none());
        // A page cannot invent a kind of block.
        assert!(
            serde_json::from_value::<Article>(
                json!({ "blocks": [{ "kind": "script", "runs": [] }] })
            )
            .is_err()
        );
    }
}
