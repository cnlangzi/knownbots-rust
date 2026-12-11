//! The registry of the bots: the embedded definitions, the definitions an
//! operator overrides, and the contract the definitions have to satisfy.

mod common;
#[path = "common/dns.rs"]
mod dns;

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use common::{Source, Sources};
use dns::DNS_CRAWLERS;
use knownbots::{
    BotCategory, BotKind, EMBEDDED_CONFIGS, load_bots, load_bots_with_errors, vendor_for,
};

#[cfg(feature = "full")]
use knownbots::{Validator, ValidatorOptions};

/// Every file of the `conf.d/` directory of the crate.
fn definition_files() -> Vec<String> {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("conf.d");
    let mut files: Vec<String> = std::fs::read_dir(&directory)
        .expect("conf.d/ must be readable")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".yaml") || name.ends_with(".yml"))
        .collect();
    files.sort();
    files
}

/// Every source file of the crate.
fn source_files(directory: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(directory).expect("src/ must be readable") {
        let path = entry.expect("the entry must be readable").path();
        if path.is_dir() {
            files.extend(source_files(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    files
}

/// The paragraph of the documentation of the provider-health check that states
/// the census of the registry.
///
/// The paragraph names the number of the crawlers, and the number of those
/// that depend on each source. It is read as text, so that the numbers it
/// holds are the numbers the registry holds.
fn census_of_the_health_check() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/provider_health.rs");
    let source = std::fs::read_to_string(&path).expect("the module must be readable");
    let documentation = source
        .lines()
        .take_while(|line| line.starts_with("//!"))
        .map(|line| line.trim_start_matches("//!").trim())
        .collect::<Vec<_>>()
        .join("\n");
    documentation
        .split("\n\n")
        .map(|paragraph| paragraph.replace('\n', " "))
        .find(|paragraph| {
            paragraph
                .chars()
                .any(|character| character.is_ascii_digit())
        })
        .unwrap_or_default()
}

/// The numbers a text holds, in the order of the text.
fn numbers(text: &str) -> Vec<usize> {
    let mut numbers = Vec::new();
    let mut digits = String::new();
    for character in text.chars() {
        if character.is_ascii_digit() {
            digits.push(character);
            continue;
        }
        if !digits.is_empty() {
            numbers.push(digits.parse().expect("a number"));
            digits.clear();
        }
    }
    if !digits.is_empty() {
        numbers.push(digits.parse().expect("a number"));
    }
    numbers
}

#[test]
fn the_embedded_definitions_load() {
    let bots = load_bots(None).expect("the embedded definitions must load");
    assert_eq!(bots.len(), 80, "loaded {} bots", bots.len());
    assert!(bots.iter().any(|bot| bot.name == "googlebot"));
    assert!(bots.iter().any(|bot| bot.name == "claudebot"));
    assert!(bots.iter().any(|bot| bot.name == "mediapartners-google"));
}

/// The counts the documentation of the provider-health check states.
///
/// The check reads every source of the registry, so the numbers it names have
/// to be the numbers the registry holds — the check itself only runs against
/// the internet.
///
/// The numbers are read out of the documentation of the check, so that the two
/// cannot drift apart: a number that drifts still reads well, and nobody
/// learns that it lies.
#[test]
fn the_counts_of_the_registry_are_the_counts_the_health_check_names() {
    let bots = load_bots(None).expect("the embedded definitions must load");
    let count = |source: Source| {
        bots.iter()
            .filter(|bot| Sources::of(bot).contains(&source))
            .count()
    };

    let registry = vec![
        bots.len(),
        count(Source::List),
        count(Source::Dns),
        count(Source::Static),
    ];
    let census = numbers(&census_of_the_health_check());
    assert_eq!(
        census, registry,
        "the documentation of the health check names {census:?} — the crawlers, the list-backed, the DNS-backed and the static ones — the registry holds {registry:?}"
    );
}

/// The crawler of Common Crawl depends on two sources.
///
/// The vendor publishes an address space for the crawler and keeps the reverse
/// DNS of its addresses, so the definition names both of them.
#[test]
fn the_crawler_of_common_crawl_depends_on_two_sources() {
    let bots = load_bots(None).expect("the embedded definitions must load");
    let ccbot = bots
        .iter()
        .find(|bot| bot.name == "ccbot")
        .expect("ccbot in the registry");
    let sources = Sources::of(ccbot);
    assert!(
        sources.contains(&Source::List),
        "the crawler names no published address space"
    );
    assert!(
        sources.contains(&Source::Dns),
        "the crawler names no reverse DNS"
    );
    assert_eq!(sources.to_string(), "list+dns");
}

/// The size of the registry is the size the documentation of the matching
/// names.
///
/// The module documentation of the matching names the size of the table it
/// scans over. A number that drifts from the registry drifts silently — the
/// documentation still reads well and nobody learns that it lies — so the
/// number is taken out of the documentation and held to the registry.
#[test]
fn the_size_of_the_registry_is_the_size_the_documentation_names() {
    let bots = load_bots(None).expect("the embedded definitions must load");
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/index/ua.rs");
    let source = std::fs::read_to_string(&path).expect("the module must be readable");
    let documentation: String = source
        .lines()
        .take_while(|line| line.starts_with("//!"))
        .collect::<Vec<_>>()
        .join("\n");

    let mut sizes: Vec<usize> = Vec::new();
    let mut rest = documentation.as_str();
    while let Some(index) = rest.find('~') {
        rest = &rest[index + 1..];
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() || !rest[digits.len()..].trim_start().starts_with("entries") {
            continue;
        }
        sizes.push(digits.parse().expect("a number of entries"));
    }

    assert_eq!(
        sizes.len(),
        1,
        "the module documentation names the size of the registry once: {sizes:?}"
    );
    assert_eq!(
        sizes[0],
        bots.len(),
        "the module documentation names {} entries, the registry holds {}",
        sizes[0],
        bots.len()
    );
}

#[test]
fn every_definition_file_is_embedded() {
    let embedded: HashSet<&str> = EMBEDDED_CONFIGS.iter().map(|(name, _)| *name).collect();
    let files = definition_files();
    assert!(!files.is_empty());
    for file in &files {
        assert!(
            embedded.contains(file.as_str()),
            "{file} is not embedded — list it in EMBEDDED_CONFIGS (src/model/registry.rs)"
        );
    }
}

#[test]
fn every_embedded_definition_is_a_file_of_the_directory() {
    let files: HashSet<String> = definition_files().into_iter().collect();
    for (name, _) in EMBEDDED_CONFIGS {
        assert!(
            files.contains(*name),
            "{name} is embedded but does not exist in conf.d/"
        );
    }
}

#[test]
fn the_names_of_the_registry_are_unique() {
    let bots = load_bots(None).expect("the embedded definitions must load");
    let names: HashSet<&str> = bots.iter().map(|bot| bot.name.as_str()).collect();
    assert_eq!(names.len(), bots.len());
}

#[test]
fn the_markers_of_the_registry_are_not_empty() {
    let bots = load_bots(None).expect("the embedded definitions must load");
    for bot in &bots {
        assert!(!bot.ua.is_empty(), "bot {} has no marker", bot.name);
    }
}

#[test]
fn an_override_replaces_the_definition_of_the_bot() {
    let directory = tempfile::tempdir().unwrap();
    let conf = directory.path().join("conf.d");
    std::fs::create_dir_all(&conf).unwrap();
    std::fs::write(
        conf.join("googlebot.yaml"),
        "name: googlebot\ncategory: search_engine\nua: \"Googlebot\"\nvendor: \"Example\"\ncustom:\n  - \"66.249.64.0/19\"\n",
    )
    .unwrap();

    let bots = load_bots(Some(directory.path())).expect("the override must load");
    let google = bots.iter().find(|bot| bot.name == "googlebot").unwrap();
    assert_eq!(google.vendor, "Example");
    assert_eq!(google.custom.len(), 1);
}

#[test]
fn a_malformed_override_is_skipped_and_reported() {
    let directory = tempfile::tempdir().unwrap();
    let conf = directory.path().join("conf.d");
    std::fs::create_dir_all(&conf).unwrap();
    let broken = conf.join("broken.yaml");
    std::fs::write(&broken, "name: brokenbot\n  ua: [unclosed\n").unwrap();

    let (bots, errors) =
        load_bots_with_errors(Some(directory.path())).expect("the registry must load");
    assert!(!bots.iter().any(|bot| bot.name == "brokenbot"));
    assert!(bots.iter().any(|bot| bot.name == "googlebot"));
    assert_eq!(errors.len(), 1, "errors: {errors:?}");
    assert_eq!(errors[0].path, broken.display().to_string());
}

#[test]
fn the_vendor_of_a_bot_is_guessed_from_its_name() {
    assert_eq!(vendor_for("googlebot"), "Google");
    assert_eq!(vendor_for("bingbot"), "Microsoft");
    assert_eq!(vendor_for("claudebot"), "Anthropic");
    assert_eq!(vendor_for("claude-searchbot"), "Anthropic");
    assert_eq!(vendor_for("claude-user"), "Anthropic");
    assert_eq!(vendor_for("oai-adsbot"), "OpenAI");
    assert_eq!(vendor_for("amzn-searchbot"), "Amazon");
    assert_eq!(vendor_for("amzn-user"), "Amazon");
    assert_eq!(vendor_for("mistralai-user"), "Mistral");
    assert_eq!(vendor_for("mistralai-index"), "Mistral");
    assert_eq!(vendor_for("duckassistbot"), "DuckDuckGo");
    assert_eq!(vendor_for("youbot"), "You.com");
    assert_eq!(vendor_for("censysinspect"), "Censys");
    assert_eq!(vendor_for("dataforseobot"), "DataForSEO");
    assert_eq!(vendor_for("hetrixtools"), "HetrixTools");
    assert_eq!(vendor_for("meta-externalfetcher"), "Meta");
    assert_eq!(vendor_for("meta-webindexer"), "Meta");
    assert_eq!(vendor_for("seznambot"), "Seznam");
    assert_eq!(vendor_for("seokicks"), "SEOkicks");
    assert_eq!(vendor_for("sitebulb"), "Sitebulb");
    assert_eq!(vendor_for("yeti"), "Naver");
    assert_eq!(vendor_for("mojeekbot"), "Mojeek");
    assert_eq!(vendor_for("semrushbot-si"), "Semrush");
    assert_eq!(vendor_for("semrushbot-swa"), "Semrush");
    assert_eq!(vendor_for("siteauditbot"), "Semrush");
    assert_eq!(vendor_for("splitsignalbot"), "Semrush");
    assert_eq!(vendor_for("kimbot"), "Moonshot");
    assert_eq!(vendor_for("kimi-searchbot"), "Moonshot");
    assert_eq!(vendor_for("kimi-user"), "Moonshot");
    assert_eq!(vendor_for("hyspider"), "Tencent");
    assert_eq!(vendor_for("shapbot"), "Parallel");
    assert_eq!(vendor_for("a-bot-that-does-not-exist"), "Unknown");
}

/// The definitions of the crawlers of OpenAI hold the fields the vendor
/// publishes.
///
/// A crawler the registry does not name is a crawler no host can recognise, and
/// a crawler that is verified by a source the vendor does not publish is
/// verified by a rule broader than the vendor's.
#[test]
fn the_definitions_of_the_crawlers_of_openai_hold_their_fields() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let adsbot = bots
        .iter()
        .find(|bot| bot.name == "oai-adsbot")
        .expect("oai-adsbot in the registry");
    assert_eq!(adsbot.kind, BotKind::Monitor);
    assert_eq!(adsbot.vendor, "OpenAI");
    assert_eq!(adsbot.ua, "OAI-AdsBot");
    assert_eq!(adsbot.parser, "google");
    assert_eq!(adsbot.urls, ["https://openai.com/adsbot.json"]);

    let chatgpt = bots
        .iter()
        .find(|bot| bot.name == "chatgpt-user")
        .expect("chatgpt-user in the registry");
    assert_eq!(chatgpt.kind, BotKind::AIAssist);
    assert_eq!(chatgpt.vendor, "OpenAI");
    assert_eq!(chatgpt.ua, "ChatGPT-User");
    assert_eq!(chatgpt.parser, "google");
    assert_eq!(chatgpt.urls, ["https://openai.com/chatgpt-user.json"]);
    assert!(
        !chatgpt.rdns,
        "the crawler is verified by its published list"
    );
    assert!(
        chatgpt.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
}

/// The definitions of the crawlers of Anthropic hold the fields the vendor
/// publishes.
///
/// A crawler the registry does not name is a crawler no host can recognise, and
/// a crawler that is verified by a source the vendor does not publish is
/// verified by a rule broader than the vendor's.
#[test]
fn the_definitions_of_the_crawlers_of_anthropic_hold_their_fields() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let searchbot = bots
        .iter()
        .find(|bot| bot.name == "claude-searchbot")
        .expect("claude-searchbot in the registry");
    assert_eq!(searchbot.kind, BotKind::AIAssist);
    assert_eq!(searchbot.vendor, "Anthropic");
    assert_eq!(searchbot.ua, "Claude-SearchBot");
    assert_eq!(searchbot.parser, "google");
    assert_eq!(searchbot.urls, ["https://claude.com/crawling/bots.json"]);
    assert!(
        !searchbot.rdns,
        "the crawler is verified by its published list"
    );
    assert!(
        searchbot.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );

    let user = bots
        .iter()
        .find(|bot| bot.name == "claude-user")
        .expect("claude-user in the registry");
    assert_eq!(user.kind, BotKind::AIAssist);
    assert_eq!(user.vendor, "Anthropic");
    assert_eq!(user.ua, "Claude-User");
    assert_eq!(user.parser, "google");
    assert_eq!(user.urls, ["https://claude.com/crawling/bots.json"]);
    assert!(!user.rdns, "the crawler is verified by its published list");
    assert!(
        user.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );

    let claudebot = bots
        .iter()
        .find(|bot| bot.name == "claudebot")
        .expect("claudebot in the registry");
    assert_eq!(claudebot.kind, BotKind::AITraining);
    assert_eq!(claudebot.vendor, "Anthropic");
    assert_eq!(claudebot.ua, "ClaudeBot");
    assert_eq!(claudebot.parser, "google");
    assert_eq!(claudebot.urls, ["https://claude.com/crawling/bots.json"]);
    assert!(
        !claudebot.rdns,
        "the crawler is verified by its published list"
    );
    assert!(
        claudebot.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
}

/// The definitions of the crawlers of Mistral hold the fields the vendor
/// publishes.
///
/// A crawler the registry does not name is a crawler no host can recognise, and
/// a crawler that is verified by a source the vendor does not publish is
/// verified by a rule broader than the vendor's.
#[test]
fn the_definitions_of_the_crawlers_of_mistral_hold_their_fields() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let index = bots
        .iter()
        .find(|bot| bot.name == "mistralai-index")
        .expect("mistralai-index in the registry");
    assert_eq!(index.kind, BotKind::AIAssist);
    assert_eq!(index.vendor, "Mistral");
    assert_eq!(index.ua, "MistralAI-Index");
    assert_eq!(index.parser, "google");
    assert_eq!(index.urls, ["https://mistral.ai/mistralai-index-ips.json"]);
    assert!(!index.rdns, "the crawler is verified by its published list");
    assert!(
        index.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
    assert!(
        index.custom.is_empty(),
        "the crawler states no prefix of its own"
    );

    let user = bots
        .iter()
        .find(|bot| bot.name == "mistralai-user")
        .expect("mistralai-user in the registry");
    assert_eq!(user.kind, BotKind::AIAssist);
    assert_eq!(user.vendor, "Mistral");
    assert_eq!(user.ua, "MistralAI-User");
    assert_eq!(user.parser, "google");
    assert_eq!(user.urls, ["https://mistral.ai/mistralai-user-ips.json"]);
    assert!(!user.rdns, "the crawler is verified by its published list");
    assert!(
        user.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
    assert!(
        user.custom.is_empty(),
        "the crawler states no prefix of its own"
    );
}

/// The definitions of the crawlers of Amazon hold the fields the vendor
/// publishes.
///
/// A crawler the registry does not name is a crawler no host can recognise, and
/// a crawler that is verified by a source the vendor does not publish is
/// verified by a rule broader than the vendor's.
#[test]
fn the_definitions_of_the_crawlers_of_amazon_hold_their_fields() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let searchbot = bots
        .iter()
        .find(|bot| bot.name == "amzn-searchbot")
        .expect("amzn-searchbot in the registry");
    assert_eq!(searchbot.kind, BotKind::AIAssist);
    assert_eq!(searchbot.vendor, "Amazon");
    assert_eq!(searchbot.ua, "Amzn-SearchBot");
    assert_eq!(searchbot.parser, "amazon");
    assert_eq!(
        searchbot.urls,
        ["https://developer.amazon.com/amazonbot/searchbot-ip-addresses"]
    );
    assert!(
        !searchbot.rdns,
        "the crawler is verified by its published list"
    );
    assert!(
        searchbot.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );

    let user = bots
        .iter()
        .find(|bot| bot.name == "amzn-user")
        .expect("amzn-user in the registry");
    assert_eq!(user.kind, BotKind::AIAssist);
    assert_eq!(user.vendor, "Amazon");
    assert_eq!(user.ua, "Amzn-User");
    assert_eq!(user.parser, "amazon");
    assert_eq!(
        user.urls,
        ["https://developer.amazon.com/amazonbot/live-ip-addresses"]
    );
    assert!(!user.rdns, "the crawler is verified by its published list");
    assert!(
        user.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
}

/// The definitions of the crawlers of DuckDuckGo hold the fields the vendor
/// publishes.
///
/// A crawler the registry does not name is a crawler no host can recognise, and
/// a crawler that is verified by a source the vendor does not publish is
/// verified by a rule broader than the vendor's.
#[test]
fn the_definitions_of_the_crawlers_of_duckduck_go_hold_their_fields() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let assist = bots
        .iter()
        .find(|bot| bot.name == "duckassistbot")
        .expect("duckassistbot in the registry");
    assert_eq!(assist.kind, BotKind::AIAssist);
    assert_eq!(assist.vendor, "DuckDuckGo");
    assert_eq!(assist.ua, "DuckAssistBot");
    assert_eq!(assist.parser, "google");
    assert_eq!(assist.urls, ["https://duckduckgo.com/duckassistbot.json"]);
    assert!(
        !assist.rdns,
        "the crawler is verified by its published list"
    );
    assert!(
        assist.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
    assert!(
        assist.custom.is_empty(),
        "the crawler states no prefix of its own"
    );

    let search = bots
        .iter()
        .find(|bot| bot.name == "duckduckbot")
        .expect("duckduckbot in the registry");
    assert_eq!(search.kind, BotKind::SearchEngine);
    assert_eq!(search.vendor, "DuckDuckGo");
    assert_eq!(search.ua, "DuckDuckBot");
    assert_eq!(search.parser, "google");
    assert_eq!(search.urls, ["https://duckduckgo.com/duckduckbot.json"]);
    assert!(
        !search.rdns,
        "the crawler is verified by its published list"
    );
    assert!(
        search.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
}

/// The definitions of the crawlers of Moonshot and of Tencent hold the fields
/// the vendors publish.
///
/// A crawler the registry does not name is a crawler no host can recognise, and
/// a crawler that is verified by a source the vendor does not publish is
/// verified by a rule broader than the vendor's. Each of these vendors
/// publishes the address space of every one of its crawlers and keeps no
/// reverse name for them, so the definition names the document alone.
#[test]
fn the_definitions_of_the_crawlers_of_moonshot_and_of_tencent_hold_their_fields() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let training = bots
        .iter()
        .find(|bot| bot.name == "kimbot")
        .expect("kimbot in the registry");
    assert_eq!(training.kind, BotKind::AITraining);
    assert_eq!(training.vendor, "Moonshot");
    assert_eq!(training.ua, "KimiBot");
    assert_eq!(training.parser, "google");
    assert_eq!(training.urls, ["https://www.kimi.ai/policies/kimibot.json"]);
    assert!(
        !training.rdns,
        "the crawler is verified by its published list"
    );
    assert!(
        training.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
    assert!(
        training.custom.is_empty(),
        "the crawler states no prefix of its own"
    );
    assert_eq!(training.sample, None);

    let search = bots
        .iter()
        .find(|bot| bot.name == "kimi-searchbot")
        .expect("kimi-searchbot in the registry");
    assert_eq!(search.kind, BotKind::AIAssist);
    assert_eq!(search.vendor, "Moonshot");
    assert_eq!(search.ua, "Kimi-SearchBot");
    assert_eq!(search.parser, "google");
    assert_eq!(
        search.urls,
        ["https://www.kimi.ai/policies/kimi-searchbot.json"]
    );
    assert!(
        !search.rdns,
        "the crawler is verified by its published list"
    );
    assert!(
        search.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
    assert!(
        search.custom.is_empty(),
        "the crawler states no prefix of its own"
    );
    assert_eq!(search.sample, None);

    let user = bots
        .iter()
        .find(|bot| bot.name == "kimi-user")
        .expect("kimi-user in the registry");
    assert_eq!(user.kind, BotKind::AIAssist);
    assert_eq!(user.vendor, "Moonshot");
    assert_eq!(user.ua, "Kimi-User");
    assert_eq!(user.parser, "google");
    assert_eq!(user.urls, ["https://www.kimi.ai/policies/kimi-user.json"]);
    assert!(!user.rdns, "the crawler is verified by its published list");
    assert!(
        user.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
    assert!(
        user.custom.is_empty(),
        "the crawler states no prefix of its own"
    );
    assert_eq!(user.sample, None);

    let hy = bots
        .iter()
        .find(|bot| bot.name == "hyspider")
        .expect("hyspider in the registry");
    assert_eq!(hy.kind, BotKind::AITraining);
    assert_eq!(hy.vendor, "Tencent");
    assert_eq!(hy.ua, "HySpider");
    assert_eq!(hy.parser, "google");
    assert_eq!(hy.urls, ["https://hy.tencent.com/policy/hyspider.json"]);
    assert!(!hy.rdns, "the crawler is verified by its published list");
    assert!(
        hy.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
    assert!(
        hy.custom.is_empty(),
        "the crawler states no prefix of its own"
    );
    assert_eq!(hy.sample, None);
}

/// The definition of the crawler of Parallel holds the fields the vendor
/// publishes.
///
/// A crawler the registry does not name is a crawler no host can recognise, and
/// a crawler that is verified by a source the vendor does not publish is
/// verified by a rule broader than the vendor's. The vendor publishes the
/// address space of the crawler and keeps no reverse name for it, so the
/// definition names the document alone.
#[test]
fn the_definition_of_the_crawler_of_parallel_holds_the_fields_the_vendor_publishes() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let crawler = bots
        .iter()
        .find(|bot| bot.name == "shapbot")
        .expect("shapbot in the registry");
    assert_eq!(crawler.kind, BotKind::SearchEngine);
    assert_eq!(crawler.category, BotCategory::SearchEngine);
    assert_eq!(crawler.vendor, "Parallel");
    assert_eq!(crawler.ua, "ShapBot");
    assert_eq!(crawler.parser, "google");
    assert_eq!(
        crawler.urls,
        ["https://docs.parallel.ai/resources/shapbot.json"]
    );
    assert!(
        !crawler.rdns,
        "the crawler is verified by its published list"
    );
    assert!(
        crawler.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
    assert!(
        crawler.custom.is_empty(),
        "the crawler states no prefix of its own"
    );
    assert_eq!(crawler.sample, None);
}

/// The definition of the crawler of You.com holds the fields the vendor
/// publishes.
///
/// The vendor states the address space of the crawler as one network and
/// publishes no machine-readable list of it, so the definition holds the
/// network itself. A definition that named a broader address space would
/// verify a request that the vendor does not own.
#[test]
fn the_definition_of_the_crawler_of_you_com_holds_the_fields_the_vendor_publishes() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let youbot = bots
        .iter()
        .find(|bot| bot.name == "youbot")
        .expect("youbot in the registry");
    assert_eq!(youbot.kind, BotKind::SearchEngine);
    assert_eq!(youbot.vendor, "You.com");
    assert_eq!(youbot.ua, "YouBot");
    assert!(
        youbot.urls.is_empty(),
        "the vendor publishes no machine-readable list of the address space"
    );
    assert!(
        !youbot.rdns,
        "the crawler is verified by its stated prefixes"
    );
    assert!(
        youbot.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
    let prefixes: Vec<String> = youbot.custom.iter().map(|net| net.to_string()).collect();
    assert_eq!(prefixes, ["68.67.112.0/24"]);
}

/// The definition of the crawler of Mojeek holds the fields the vendor
/// publishes.
///
/// The vendor publishes an address space for the crawler and keeps the reverse
/// DNS of its addresses, so the definition names both of them: the document is
/// the fast path of the verification and the reverse DNS the second one.
#[test]
fn the_definition_of_the_crawler_of_mojeek_holds_the_fields_the_vendor_publishes() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let mojeek = bots
        .iter()
        .find(|bot| bot.name == "mojeekbot")
        .expect("mojeekbot in the registry");
    assert_eq!(mojeek.kind, BotKind::SearchEngine);
    assert_eq!(mojeek.vendor, "Mojeek");
    assert_eq!(mojeek.ua, "MojeekBot");
    assert_eq!(mojeek.parser, "google");
    assert_eq!(mojeek.urls, ["https://www.mojeek.com/mojeekbot.json"]);
    assert!(mojeek.rdns, "the crawler carries no reverse DNS");
    assert_eq!(mojeek.domains, ["mojeek.com"]);
    assert!(
        mojeek.custom.is_empty(),
        "the crawler states no prefix of its own"
    );
}

/// The definition of the crawler of ByteDance holds the fields the vendor
/// publishes.
///
/// The vendor publishes the address space of the crawler as ten networks and
/// keeps the reverse names of its addresses, but the names never confirm
/// forward — the crate cannot verify the crawler by them, so the definition
/// holds the networks the vendor publishes. A definition that named the reverse
/// DNS would carry a name that matches traffic the crate can never verify.
#[test]
fn the_definition_of_the_crawler_of_bytedance_holds_the_fields_the_vendor_publishes() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let bytespider = bots
        .iter()
        .find(|bot| bot.name == "bytespider")
        .expect("bytespider in the registry");
    assert_eq!(bytespider.kind, BotKind::AITraining);
    assert_eq!(bytespider.vendor, "ByteDance");
    assert_eq!(bytespider.ua, "Bytespider");
    assert!(
        bytespider.urls.is_empty(),
        "the vendor publishes no machine-readable list of the address space"
    );
    assert!(
        !bytespider.rdns,
        "the reverse names of the crawler never confirm forward"
    );
    assert!(
        bytespider.domains.is_empty(),
        "the crawler has no reverse DNS source"
    );
    let prefixes: Vec<String> = bytespider
        .custom
        .iter()
        .map(|net| net.to_string())
        .collect();
    assert_eq!(
        prefixes,
        [
            "110.249.201.0/24",
            "110.249.202.0/24",
            "111.225.148.0/24",
            "111.225.149.0/24",
            "220.243.135.0/24",
            "220.243.136.0/24",
            "220.243.188.0/24",
            "220.243.189.0/24",
            "60.8.123.0/24",
            "60.8.151.0/24",
        ]
    );
}

/// The definition of the crawler of Baidu states the sample it was confirmed
/// with.
///
/// The vendor publishes no address list for the crawler, so the reverse names of
/// its addresses are the only path to it. The sample is the address a reverse
/// name confirmed forward to, and the health check judges the crawler by it.
#[test]
fn the_definition_of_the_crawler_of_baidu_states_the_sample_it_was_confirmed_with() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let baiduspider = bots
        .iter()
        .find(|bot| bot.name == "baiduspider")
        .expect("baiduspider in the registry");
    assert_eq!(baiduspider.kind, BotKind::SearchEngine);
    assert_eq!(baiduspider.vendor, "Baidu");
    assert_eq!(baiduspider.ua, "Baiduspider");
    assert!(
        baiduspider.rdns,
        "the crawler is verified by the reverse DNS of its vendor"
    );
    assert_eq!(baiduspider.domains, ["baidu.com", "baidu.jp"]);
    assert_eq!(
        baiduspider.sample,
        Some("220.181.108.94".parse::<IpAddr>().unwrap())
    );
}

#[test]
fn the_kinds_of_the_registry_are_known() {
    let bots = load_bots(None).expect("the embedded definitions must load");
    for bot in &bots {
        assert_ne!(bot.kind, BotKind::Unknown, "bot {} names no kind", bot.name);
    }
}

/// The category of a crawler is the one its definition states.
///
/// The bucket of a crawler is a fact of its definition, and the crate never
/// derives it: the crawler that reaches the registry carries the category of
/// the document it was loaded from.
#[test]
fn the_category_of_a_crawler_is_the_one_its_definition_states() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    for (filename, data) in EMBEDDED_CONFIGS {
        let document: serde_yaml::Value =
            serde_yaml::from_str(data).expect("the definition must be YAML");
        let name = document
            .get("name")
            .and_then(serde_yaml::Value::as_str)
            .unwrap_or_else(|| panic!("{filename} names no crawler"));
        let stated = document
            .get("category")
            .and_then(serde_yaml::Value::as_str)
            .unwrap_or_else(|| panic!("{filename} states no category"));
        let bot = bots
            .iter()
            .find(|bot| bot.name == name)
            .unwrap_or_else(|| panic!("{name} in the registry"));
        assert_eq!(
            bot.category.as_str(),
            stated,
            "the crawler {name} does not carry the category its definition states"
        );
    }
}

/// The census of the registry by category.
///
/// The category of a crawler is a fact of its definition, so the census is a
/// fact of the registry as well: a crawler the registry gains moves the
/// numbers, and the numbers are the buckets a host reads.
#[test]
fn the_census_of_the_registry_by_category_is_fixed() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let mut census: HashMap<BotCategory, Vec<&str>> = HashMap::new();
    for bot in &bots {
        census
            .entry(bot.category)
            .or_default()
            .push(bot.name.as_str());
    }
    for names in census.values_mut() {
        names.sort_unstable();
    }

    let count = |category: BotCategory| census.get(&category).map_or(0, Vec::len);
    assert_eq!(count(BotCategory::SearchEngine), 28);
    assert_eq!(count(BotCategory::AiBot), 29);
    assert_eq!(count(BotCategory::Social), 11);
    assert_eq!(count(BotCategory::Monitoring), 8);
    assert_eq!(count(BotCategory::AdsBot), 4);
    assert_eq!(
        count(BotCategory::SearchEngine)
            + count(BotCategory::AiBot)
            + count(BotCategory::Social)
            + count(BotCategory::Monitoring)
            + count(BotCategory::AdsBot),
        bots.len(),
        "every crawler of the registry is in one of the five buckets"
    );

    let ads = census
        .get(&BotCategory::AdsBot)
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        ads,
        [
            "adsbot",
            "adsbot-mobile",
            "mediapartners-google",
            "oai-adsbot"
        ]
    );
}

/// The API of the crate carries the registry, the validator and the result of a
/// verification. The test names every one of them, so that a rename cannot
/// pass unnoticed.
#[test]
#[allow(clippy::type_complexity)]
fn the_api_carries_the_registry_the_validator_and_the_result() {
    use knownbots::{
        Bot, BotCategory, BotConfigError, BotKind, BotRefreshState, BotRefreshStatus, ConfigError,
        RefreshFailure, Validator, ValidatorOptions, VerifyResult, VerifyStatus, contains_word,
        find_bot_by_ua, load_bots, load_bots_with_errors, match_domain, vendor_for,
    };

    fn assert_type<T>() {}

    assert_type::<Bot>();
    assert_type::<BotCategory>();
    assert_type::<BotKind>();
    assert_type::<BotConfigError>();
    assert_type::<BotRefreshState>();
    assert_type::<BotRefreshStatus>();
    assert_type::<RefreshFailure>();
    assert_type::<Validator>();
    assert_type::<ValidatorOptions>();
    assert_type::<VerifyResult>();
    assert_type::<VerifyStatus>();

    let _: fn(Option<&Path>) -> Result<Vec<Bot>, ConfigError> = load_bots;
    let _: fn(Option<&Path>) -> Result<(Vec<Bot>, Vec<BotConfigError>), ConfigError> =
        load_bots_with_errors;
    let _: fn(&str) -> &'static str = vendor_for;
    let _: fn(&str, &[String]) -> bool = match_domain;
    let _: fn(&str, &str) -> bool = contains_word;
    let _: fn(&str, &[Bot]) -> Option<usize> = find_bot_by_ua;
}

/// The wire label of a category is written once, in the crate.
///
/// The crate owns the vocabulary of the categories, so that a host that
/// persists a label reads the label of the crate. A label that is written
/// twice is a label that can drift: one of the copies answers a host and the
/// other one answers a test, and the difference between them is silent.
#[test]
fn the_wire_labels_of_the_categories_are_written_once() {
    // The labels are searched as the string literals they would be written as,
    // so that a word in a comment does not fail the suite.
    let labels = [
        "\"search_engine\"",
        "\"ai_bot\"",
        "\"social\"",
        "\"monitoring\"",
        "\"ads_bot\"",
    ];
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut counts = vec![0usize; labels.len()];
    for file in source_files(&source) {
        let text = std::fs::read_to_string(&file).expect("the source must be readable");
        for (index, label) in labels.iter().enumerate() {
            counts[index] += text.matches(label).count();
        }
    }
    for (label, count) in labels.iter().zip(counts) {
        assert_eq!(
            count, 1,
            "the label {label} is written {count} times in src/ — it belongs to the table of the categories"
        );
    }
}

/// The crate guesses no category from the name of a crawler.
///
/// The bucket of a crawler is a fact of its definition. A crawler whose id
/// looks like the id of an advertising crawler, and that states another
/// category, keeps that category: the name of a crawler says nothing about
/// the bucket it is grouped into.
#[test]
fn the_crate_guesses_no_category_from_the_name_of_a_crawler() {
    let directory = tempfile::tempdir().unwrap();
    let conf = directory.path().join("conf.d");
    std::fs::create_dir_all(&conf).unwrap();
    let names = ["ads-something", "mediapartners-something", "shadsbot"];
    for name in names {
        std::fs::write(
            conf.join(format!("{name}.yaml")),
            format!("name: {name}\ncategory: monitoring\nua: \"{name}\"\nvendor: \"Example\"\n"),
        )
        .unwrap();
    }

    let bots = load_bots(Some(directory.path())).expect("the overrides must load");
    for name in names {
        let bot = bots
            .iter()
            .find(|bot| bot.name == name)
            .unwrap_or_else(|| panic!("{name} in the registry"));
        assert_eq!(
            bot.category,
            BotCategory::Monitoring,
            "the category of {name} was guessed from its name"
        );
    }
}

/// The background work runs on a thread of the crate, so the host needs no
/// runtime for it — and the thread stops when the validator is dropped.
#[cfg(feature = "full")]
#[test]
fn the_background_work_needs_no_runtime_of_the_host() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let validator = Validator::new(ValidatorOptions {
        root: directory.path().to_path_buf(),
        // The worker does not touch the network in this test.
        refresh_on_start: false,
        ..ValidatorOptions::default()
    })
    .expect("a validator");

    assert!(validator.start_background(), "the worker must start");
    // The second call does nothing.
    assert!(!validator.start_background());

    validator.shutdown();
    drop(validator);
}

/// The definitions of the crawlers that are known only by their reverse DNS
/// hold the fields the vendor publishes.
///
/// A crawler the registry does not name is a crawler no host can recognise, and
/// a crawler that is verified by a source the vendor does not publish is
/// verified by a rule broader than the vendor's. Each of these crawlers is
/// verified by the reverse DNS of its vendor, so the definition names the
/// domain of the vendor and the address the crawler was confirmed with.
#[test]
fn the_definitions_of_the_crawlers_of_the_reverse_dns_hold_their_fields() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    for crawler in DNS_CRAWLERS {
        let bot = bots
            .iter()
            .find(|bot| bot.name == crawler.name)
            .unwrap_or_else(|| panic!("{} in the registry", crawler.name));
        assert_eq!(bot.kind, crawler.kind);
        assert_eq!(bot.vendor, crawler.vendor);
        assert_eq!(bot.ua, crawler.marker);
        assert!(
            bot.urls.is_empty(),
            "the definition of {} states no published address space",
            crawler.name
        );
        assert!(
            bot.rdns,
            "the crawler {} is verified by the reverse DNS of its vendor",
            crawler.name
        );
        assert_eq!(bot.domains, crawler.domains);
        assert!(
            bot.custom.is_empty(),
            "the crawler {} states no prefix of its own",
            crawler.name
        );
        assert_eq!(
            bot.sample,
            Some(crawler.sample.parse().expect("an address")),
            "the sample of {} is not the address the definition states",
            crawler.name
        );
        assert!(
            crawler.sample_is_under_a_domain(),
            "the reverse name of the sample of {} is under none of its domains",
            crawler.name
        );
    }
}

/// The definition of the crawler of Common Crawl states the sample it was
/// confirmed with.
///
/// The vendor publishes an address space for the crawler and keeps the reverse
/// names of its addresses, so the definition names both of them. The sample is
/// the address a reverse name confirmed forward to, and the health check
/// judges the reverse DNS of the crawler by it.
#[test]
fn the_definition_of_the_crawler_of_common_crawl_states_the_sample_it_was_confirmed_with() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let ccbot = bots
        .iter()
        .find(|bot| bot.name == "ccbot")
        .expect("ccbot in the registry");
    assert_eq!(ccbot.kind, BotKind::AITraining);
    assert_eq!(ccbot.vendor, "CommonCrawl");
    assert_eq!(ccbot.ua, "CCBot");
    assert!(
        ccbot.rdns,
        "the crawler is verified by the reverse DNS of its vendor"
    );
    assert_eq!(ccbot.domains, ["commoncrawl.org"]);
    assert_eq!(ccbot.sample, Some("3.41.188.33".parse::<IpAddr>().unwrap()));
}

/// The definitions of the crawlers that carry no confirmed address state no
/// sample.
///
/// A sample is a confirmed address: the reverse name of the address has to be
/// under one of the domains of the crawler and has to resolve forward back to
/// the address. A crawler that states no sample is judged by its domains.
///
/// The reverse names of the addresses of the crawler of Discord, of the two
/// crawlers of Perplexity and of the crawler of Slack resolve in the zone of a
/// hosting provider, not in a zone of the vendor. The reverse names of the
/// addresses of the crawler of Twitter resolve under `twttr.com`, a domain of
/// the vendor that the definition does not name. The crawler of Reddit and the
/// crawler of WhatsApp have no address of their own to confirm.
#[test]
fn the_crawlers_without_a_confirmed_address_state_no_sample() {
    let bots = load_bots(None).expect("the embedded definitions must load");

    let mut sampleless: Vec<&str> = bots
        .iter()
        .filter(|bot| bot.rdns && bot.sample.is_none())
        .map(|bot| bot.name.as_str())
        .collect();
    sampleless.sort_unstable();

    assert_eq!(
        sampleless,
        [
            "discordbot",
            "perplexity-user",
            "perplexitybot",
            "redditbot",
            "slackbot",
            "twitterbot",
            "whatsapp",
        ],
        "the crawlers of the registry that carry a reverse DNS and state no sample are named here"
    );

    for name in sampleless {
        let bot = bots
            .iter()
            .find(|bot| bot.name == name)
            .unwrap_or_else(|| panic!("{name} in the registry"));
        assert!(
            !bot.domains.is_empty(),
            "the crawler {name} names the domains of its vendor"
        );
    }
}
