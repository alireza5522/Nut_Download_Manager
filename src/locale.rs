use serde_json::Value;
use std::sync::LazyLock;
pub static LANGUAGES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../ui/languages.json")).expect("language catalog")
});
pub fn dictionary(lang: &str) -> &'static Value {
    include!(concat!(env!("OUT_DIR"), "/catalog.rs"))
}
#[cfg(windows)]
pub fn label<'a>(lang: &str, english: &'a str) -> &'a str {
    dictionary(lang)[english].as_str().unwrap_or(english)
}
