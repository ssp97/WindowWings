use std::borrow::Cow;
use std::sync::LazyLock;

use fluent_bundle::{concurrent::FluentBundle, FluentArgs, FluentResource, FluentValue};
use serde::{Deserialize, Serialize};
use unic_langid::LanguageIdentifier;

const EN_US_RESOURCE: &str = include_str!("../../locales/en-US/windowwings.ftl");
const ZH_CN_RESOURCE: &str = include_str!("../../locales/zh-CN/windowwings.ftl");

static EN_US: LazyLock<FluentBundle<FluentResource>> =
    LazyLock::new(|| bundle(Locale::EnUs, EN_US_RESOURCE));
static ZH_CN: LazyLock<FluentBundle<FluentResource>> =
    LazyLock::new(|| bundle(Locale::ZhCn, ZH_CN_RESOURCE));

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "zh-CN", alias = "ZhCn")]
    ZhCn,
    #[serde(rename = "en-US", alias = "EnUs")]
    EnUs,
    #[default]
    #[serde(rename = "system", other)]
    System,
}

impl Language {
    pub const ALL: [Self; 3] = [Self::System, Self::ZhCn, Self::EnUs];

    pub fn label(self, strings: Strings) -> Cow<'static, str> {
        strings.text(match self {
            Self::System => "follow-system",
            Self::ZhCn => "language-zh-cn",
            Self::EnUs => "language-en-us",
        })
    }

    pub fn resolve(self, system: Locale) -> Locale {
        match self {
            Self::System => system,
            Self::ZhCn => Locale::ZhCn,
            Self::EnUs => Locale::EnUs,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Locale {
    #[default]
    EnUs,
    ZhCn,
}

impl Locale {
    pub const fn tag(self) -> &'static str {
        match self {
            Self::EnUs => "en-US",
            Self::ZhCn => "zh-CN",
        }
    }

    pub fn from_preferred_tags(tags: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        tags.into_iter()
            .filter_map(|tag| tag.as_ref().parse::<LanguageIdentifier>().ok())
            .find_map(|id| match id.language.as_str() {
                "en" => Some(Self::EnUs),
                "zh" => match id.script.as_ref().map(|script| script.as_str()) {
                    Some("Hans") => Some(Self::ZhCn),
                    Some(_) => None,
                    None => match id.region.as_ref().map(|region| region.as_str()) {
                        Some("HK" | "MO" | "TW") => None,
                        _ => Some(Self::ZhCn),
                    },
                },
                _ => None,
            })
            .unwrap_or_default()
    }
}

#[derive(Clone, Copy)]
pub struct Strings(Locale);

impl Strings {
    pub const fn new(locale: Locale) -> Self {
        Self(locale)
    }

    pub fn text(self, id: &'static str) -> Cow<'static, str> {
        self.lookup(id, None)
    }

    pub fn pixel_size(self, width: i32, height: i32) -> Cow<'static, str> {
        self.format(
            "pixel-size",
            [("width", width.into()), ("height", height.into())],
        )
    }

    pub fn format<'a, const N: usize>(
        self,
        id: &'static str,
        args: [(&'static str, FluentValue<'a>); N],
    ) -> Cow<'static, str> {
        let args = args.into_iter().collect::<FluentArgs<'a>>();
        self.lookup(id, Some(&args))
    }

    fn lookup(self, id: &'static str, args: Option<&FluentArgs<'_>>) -> Cow<'static, str> {
        let translation = if self.0 == Locale::ZhCn {
            format_message(&ZH_CN, id, args)
        } else {
            None
        };
        translation
            .or_else(|| format_message(&EN_US, id, args))
            .unwrap_or(Cow::Borrowed(id))
    }
}

fn bundle(locale: Locale, source: &str) -> FluentBundle<FluentResource> {
    let mut bundle = FluentBundle::new_concurrent(vec![locale.tag().parse().unwrap()]);
    // The current LTR locales use plain text in native window titles and menus.
    bundle.set_use_isolating(false);
    let resource =
        FluentResource::try_new(source.to_owned()).unwrap_or_else(|(partial, errors)| {
            eprintln!("Invalid Fluent resource ({}): {errors:?}", locale.tag());
            partial
        });
    if let Err(errors) = bundle.add_resource(resource) {
        eprintln!("Duplicate Fluent messages ({}): {errors:?}", locale.tag());
    }
    bundle
}

fn format_message<'a>(
    bundle: &'a FluentBundle<FluentResource>,
    id: &str,
    args: Option<&FluentArgs<'_>>,
) -> Option<Cow<'a, str>> {
    let pattern = bundle.get_message(id)?.value()?;
    let mut errors = Vec::new();
    let text = bundle.format_pattern(pattern, args, &mut errors);
    errors.is_empty().then_some(text)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use fluent_syntax::{ast::Entry, parser};

    use super::*;

    #[test]
    fn preferred_languages_choose_the_first_supported_locale() {
        assert_eq!(
            Locale::from_preferred_tags(["fr-FR", "zh-SG", "en-GB"]),
            Locale::ZhCn
        );
        assert_eq!(
            Locale::from_preferred_tags(["en-AU", "zh-CN"]),
            Locale::EnUs
        );
        assert_eq!(
            Locale::from_preferred_tags(["zh-Hant-HK", "zh-Hans"]),
            Locale::ZhCn
        );
        assert_eq!(
            Locale::from_preferred_tags(["zh-TW", "ja-JP"]),
            Locale::EnUs
        );
        assert_eq!(Language::ZhCn.resolve(Locale::EnUs), Locale::ZhCn);
        assert_eq!(Language::System.resolve(Locale::ZhCn), Locale::ZhCn);
    }

    #[test]
    fn language_preferences_accept_legacy_values() {
        for (input, expected) in [
            ("ZhCn", Language::ZhCn),
            ("zh-CN", Language::ZhCn),
            ("EnUs", Language::EnUs),
            ("en-US", Language::EnUs),
            ("system", Language::System),
            ("de-DE", Language::System),
        ] {
            let saved = serde_json::to_string(input).unwrap();
            assert_eq!(serde_json::from_str::<Language>(&saved).unwrap(), expected);
        }
    }

    #[test]
    fn catalogs_cover_the_same_messages_and_resolve_references() {
        fn keys(source: &str) -> BTreeSet<&str> {
            parser::parse(source)
                .expect("valid Fluent catalog")
                .body
                .into_iter()
                .filter_map(|entry| match entry {
                    Entry::Message(message) => Some(message.id.name),
                    _ => None,
                })
                .collect()
        }

        let english = keys(EN_US_RESOURCE);
        assert_eq!(english, keys(ZH_CN_RESOURCE));
        for bundle in [&*EN_US, &*ZH_CN] {
            let mut args = FluentArgs::new();
            for name in [
                "height", "number", "opacity", "scale", "value", "width", "x", "y",
            ] {
                args.set(name, 1);
            }
            for name in [
                "action",
                "device",
                "kind",
                "monitor",
                "name",
                "prefix",
                "resolution",
                "status",
                "title",
                "version",
            ] {
                args.set(name, "Sample");
            }
            for count in [0, 1, 2] {
                args.set("count", count);
                for id in &english {
                    assert!(format_message(bundle, id, Some(&args)).is_some(), "{id}");
                }
            }
        }
    }

    #[test]
    fn count_messages_follow_the_selected_language() {
        let en = Strings::new(Locale::EnUs);
        let zh = Strings::new(Locale::ZhCn);
        assert_eq!(
            en.format("flyout-active-status", [("count", 1.into())]),
            "Active · 1 zone"
        );
        assert_eq!(
            en.format("flyout-active-status", [("count", 2.into())]),
            "Active · 2 zones"
        );
        assert_eq!(
            zh.format("flyout-active-status", [("count", 1.into())]),
            "限制运行中 · 1 个区域"
        );
    }
}
