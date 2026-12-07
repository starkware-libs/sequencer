use std::time::Duration;

use alloy::transports::TransportErrorKind;
use url::Url;

use crate::ethereum_base_layer_contract::{
    redact_urls,
    EthereumBaseLayerConfig,
    EthereumBaseLayerContract,
    EthereumBaseLayerError,
};
use crate::BaseLayerContract;

#[tokio::test]
#[ignore = "This test uses external dependencies, like Infura. But still it is a good \
            reference/sanity check."]
async fn fusaka_blob_fee_sanity_check() {
    let mut config = EthereumBaseLayerConfig {
        fusaka_no_bpo_start_block_number: 0,
        bpo1_start_block_number: 0,
        bpo2_start_block_number: 0,
        timeout_millis: Duration::from_millis(5000),
        ..Default::default()
    };

    // Timeline: Sepolia went on Fusaka on epoch 272640 (slot 8724480) which is about block 9408577
    // It went on BPO1 on epoch 274176 (slot 8773632) which is about block 9456501
    // It went on BPO2 on epoch 275712 (slot 8822784) which is about block 9504747
    let infura_api_key = std::env::var("INFURA_API_KEY")
        .expect("expected infura api key to be set in INFURA_API_KEY environment variable");
    let url = Url::parse(&format!("https://sepolia.infura.io/v3/{}", infura_api_key))
        .expect("expected infura url to be valid");
    config.ordered_l1_endpoint_urls = vec![url.into()];
    let mut base_layer = EthereumBaseLayerContract::new(config.clone());

    // This is a known time when the data gas price was relatively high:
    // https://sepolia.blobscan.com/block/9716185
    // The blob fee here is 0.010629722 wei.
    let block_number = 9716185;
    let base_fee_from_blobscan = 10629722;
    let block_header = base_layer
        .get_block_header(block_number)
        .await
        .expect("expected call to get block header to succeed")
        .expect("expected block header to be found");

    assert_eq!(block_header.blob_fee, base_fee_from_blobscan);

    // Now try to unset the fusaka configuration, to see if we get a massively bigger blob fee.
    base_layer.config.fusaka_no_bpo_start_block_number = 100000000;
    base_layer.config.bpo1_start_block_number = 1000000000;
    base_layer.config.bpo2_start_block_number = 1000000000;
    let block_header = base_layer
        .get_block_header(block_number)
        .await
        .expect("expected call to get block header to succeed")
        .expect("expected block header to be found");

    assert!(block_header.blob_fee > 1000 * base_fee_from_blobscan);

    // Choose a mainnet block number that is not yet on Fusaka (but has non-zero blob fee).
    // https://blobscan.com/block/23824000
    // The blob fee here is 31.042082881 Gwei.
    let url = Url::parse(&format!("https://mainnet.infura.io/v3/{}", infura_api_key))
        .expect("expected infura url to be valid");
    config.ordered_l1_endpoint_urls = vec![url.into()];
    let mut base_layer = EthereumBaseLayerContract::new(config);
    base_layer.config.fusaka_no_bpo_start_block_number = 100000000;
    base_layer.config.bpo1_start_block_number = 1000000000;
    base_layer.config.bpo2_start_block_number = 1000000000;
    let block_number = 23824000;
    let base_fee_from_blobscan = 31042082881;
    let block_header = base_layer
        .get_block_header(block_number)
        .await
        .expect("expected call to get block header to succeed")
        .expect("expected block header to be found");
    assert_eq!(block_header.blob_fee, base_fee_from_blobscan);

    // But if we set the fusaka update to have already happened, we should get a much lower fee.
    base_layer.config.fusaka_no_bpo_start_block_number = 0;
    base_layer.config.bpo1_start_block_number = 0;
    base_layer.config.bpo2_start_block_number = 0;
    let block_header = base_layer
        .get_block_header(block_number)
        .await
        .expect("expected call to get block header to succeed")
        .expect("expected block header to be found");
    assert!(block_header.blob_fee * 1000 < base_fee_from_blobscan);
}

// A placeholder in the key position of provider URLs. Deliberately not shaped like a real key, so
// secret scanners don't flag it.
const FAKE_API_KEY: &str = "NOT-A-REAL-API-KEY";

#[test]
fn redact_urls_keeps_only_the_host() {
    let alchemy_url = format!("https://eth-mainnet.g.alchemy.com/v2/{FAKE_API_KEY}");
    let quicknode_url = format!("https://my-node.quiknode.pro/{FAKE_API_KEY}/");
    let cases = [
        (
            format!("error sending request for url ({alchemy_url})"),
            "error sending request for url (eth-mainnet.g.alchemy.com)".to_string(),
        ),
        (
            format!("reqwest::Error {{ kind: Request, url: \"{quicknode_url}\" }}"),
            "reqwest::Error { kind: Request, url: \"my-node.quiknode.pro\" }".to_string(),
        ),
        (
            format!("wss://mainnet.infura.io/ws/v3/{FAKE_API_KEY} closed"),
            "mainnet.infura.io closed".to_string(),
        ),
        ("no url here".to_string(), "no url here".to_string()),
        ("broken https:// url".to_string(), "broken <unparsable url> url".to_string()),
        // A quote is legal in user info, and must not end the URL before the key.
        (
            format!("connecting to https://user:pa'ss@eth-mainnet.g.alchemy.com/v2/{FAKE_API_KEY}"),
            "connecting to eth-mainnet.g.alchemy.com".to_string(),
        ),
        // Neither may a bracket in the path.
        (
            format!("url https://my-node.quiknode.pro/x(y/{FAKE_API_KEY}/ closed"),
            "url my-node.quiknode.pro closed".to_string(),
        ),
        // A URL that can't be parsed is dropped up to the next whitespace.
        (
            format!("https://[not-a-host]/v2/{FAKE_API_KEY}, retrying"),
            "<unparsable url>, retrying".to_string(),
        ),
        // Trailing punctuation stays; text glued to a URL is dropped with it.
        (format!("Using {alchemy_url}."), "Using eth-mainnet.g.alchemy.com.".to_string()),
        (format!("{alchemy_url},{quicknode_url}"), "eth-mainnet.g.alchemy.com".to_string()),
        (
            format!("HTTPS://eth-mainnet.g.alchemy.com/v2/{FAKE_API_KEY}"),
            "eth-mainnet.g.alchemy.com".to_string(),
        ),
        ("ftp://example.com/file".to_string(), "ftp://example.com/file".to_string()),
    ];
    for (text, expected) in cases {
        let redacted = redact_urls(&text);
        assert_eq!(redacted, expected);
        assert!(!redacted.contains(FAKE_API_KEY), "the API key leaked: {redacted}");
    }
}

#[test]
fn redact_urls_scans_long_text_once() {
    // Many URLs of one scheme: looking for each scheme from scratch per URL is quadratic.
    let text = "http://example.com/a ".repeat(20_000);
    assert_eq!(redact_urls(&text), "example.com ".repeat(20_000));
}

#[test]
fn transport_errors_do_not_leak_the_node_url() {
    let rpc_error = EthereumBaseLayerError::from(TransportErrorKind::custom_str(&format!(
        "error sending request for url (https://eth-mainnet.g.alchemy.com/v2/{FAKE_API_KEY})"
    )));
    let contract_error = EthereumBaseLayerError::from(alloy::contract::Error::TransportError(
        TransportErrorKind::custom_str(&format!(
            "error sending request for url (https://my-node.quiknode.pro/{FAKE_API_KEY}/)"
        )),
    ));

    assert_eq!(rpc_error.to_string(), "error sending request for url (eth-mainnet.g.alchemy.com)");
    for error in [rpc_error, contract_error] {
        for text in [error.to_string(), format!("{error:?}")] {
            assert!(!text.contains(FAKE_API_KEY), "the API key leaked: {text}");
        }
    }
}
