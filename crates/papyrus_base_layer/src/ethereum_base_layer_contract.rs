use std::collections::{BTreeMap, BTreeSet};
use std::future::IntoFuture;
use std::ops::RangeInclusive;
use std::time::Duration;

use alloy::dyn_abi::SolType;
use alloy::eips::eip7840;
use alloy::network::Ethereum;
use alloy::primitives::{Address, U256};
use alloy::providers::{Provider, ProviderBuilder, RootProvider};
use alloy::rpc::json_rpc::RpcError;
use alloy::rpc::types::eth::Filter as EthEventFilter;
use alloy::sol;
use alloy::sol_types::sol_data;
use alloy::transports::TransportErrorKind;
use apollo_config::converters::{
    deserialize_milliseconds_to_duration,
    deserialize_seconds_to_duration,
    deserialize_vec,
    serialize_slice,
};
use apollo_config::dumping::{ser_param, SerializeConfig};
use apollo_config::secrets::Sensitive;
use apollo_config::{ParamPath, ParamPrivacyInput, SerializedParam};
use apollo_infra_utils::url::to_safe_string;
use async_trait::async_trait;
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use starknet_api::block::{BlockHash, BlockHashAndNumber, BlockNumber, BlockTimestamp};
use starknet_api::hash::StarkHash;
use starknet_api::StarknetApiError;
use tokio::time::error::Elapsed;
use tracing::{debug, error, info, instrument, warn};
use url::Url;
use validator::{Validate, ValidationError};

use crate::eth_events::parse_event;
use crate::{
    BaseLayerContract,
    L1BlockHash,
    L1BlockHeader,
    L1BlockNumber,
    L1BlockReference,
    L1Event,
};

pub type EthereumBaseLayerResult<T> = Result<T, EthereumBaseLayerError>;
pub type EthereumContractAddress = Address;

/// Upper bound on concurrent `eth_getBlockByNumber` requests issued while resolving block
/// timestamps, so a range spanning many blocks resolves them in bounded batches rather than all at
/// once.
const MAX_CONCURRENT_BLOCK_HEADER_FETCHES: usize = 8;

#[cfg(test)]
#[path = "ethereum_base_layer_contract_test.rs"]
pub mod ethereum_base_layer_contract_test;

// Wraps the Starknet contract with a type that implements its interface, and is aware of its
// events.

#[cfg(any(test, feature = "testing"))]
// Mocked Starknet contract for testing (no governance).
sol!(
    #[sol(rpc)]
    Starknet,
    "resources/StarknetForSequencerTesting.json"
);
#[cfg(not(any(test, feature = "testing")))]
// Real Starknet contract for production.
sol!(
    #[sol(rpc)]
    Starknet,
    "resources/Starknet-0.10.3.4.json"
);

/// An interface that plays the role of the starknet L1 contract. It is able to create messages to
/// L2 from this contract, which appear on the corresponding base layer.
pub type StarknetL1Contract = Starknet::StarknetInstance<RootProvider, Ethereum>;

#[derive(Clone, Debug)]
pub struct CircularUrlIterator {
    urls: Vec<Sensitive<Url>>,
    index: usize,
}

impl CircularUrlIterator {
    pub fn new(urls: Vec<Sensitive<Url>>) -> Self {
        Self { urls, index: 0 }
    }

    pub fn get_current_url(&self) -> Sensitive<Url> {
        self.urls.get(self.index).cloned().expect("No endpoint URLs provided")
    }

    /// Returns true if the iterator is currently pointing at the primary (first) endpoint.
    pub fn is_at_primary(&self) -> bool {
        self.index == 0
    }

    /// Resets the iterator to point at the primary (first) endpoint.
    pub fn reset_to_primary(&mut self) {
        self.index = 0;
    }
}

impl Iterator for CircularUrlIterator {
    type Item = Sensitive<Url>;

    fn next(&mut self) -> Option<Self::Item> {
        self.index = (self.index + 1) % self.urls.len();
        self.urls.get(self.index).cloned()
    }
}

#[derive(Clone, Debug)]
pub struct EthereumBaseLayerContract {
    pub url_iterator: CircularUrlIterator,
    pub config: EthereumBaseLayerConfig,
    pub contract: StarknetL1Contract,
    // The URL that `contract`'s live provider is bound to. Kept in sync with `contract` on every
    // rebuild so that `get_url` reflects the endpoint actually being queried, not just the
    // iterator's position.
    node_url: Sensitive<Url>,
}

impl EthereumBaseLayerContract {
    pub fn new(config: EthereumBaseLayerConfig) -> Self {
        let url_iterator = CircularUrlIterator::new(config.ordered_l1_endpoint_urls.clone());
        let node_url = url_iterator.get_current_url();
        let contract = build_contract_instance(config.starknet_contract_address, node_url.clone());
        Self { url_iterator, contract, config, node_url }
    }
    #[cfg(any(test, feature = "testing"))]
    pub fn new_with_provider(config: EthereumBaseLayerConfig, provider: RootProvider) -> Self {
        let url_iterator = CircularUrlIterator::new(config.ordered_l1_endpoint_urls.clone());
        let node_url = url_iterator.get_current_url();
        let starknet_contract_address = config.starknet_contract_address;
        let contract = Starknet::new(starknet_contract_address, provider);
        Self { url_iterator, contract, config, node_url }
    }
}

#[async_trait]
impl BaseLayerContract for EthereumBaseLayerContract {
    type Error = EthereumBaseLayerError;

    /// Get the Starknet block that is proved on the base layer at a specific L1 block number.
    #[instrument(skip(self), err)]
    async fn get_proved_block_at(
        &mut self,
        l1_block: L1BlockNumber,
    ) -> EthereumBaseLayerResult<BlockHashAndNumber> {
        let block_id = l1_block.into();
        let call_state_block_number = self.contract.stateBlockNumber().block(block_id);
        let call_state_block_hash = self.contract.stateBlockHash().block(block_id);

        let (state_block_number, state_block_hash) = tokio::try_join!(
            call_state_block_number.call_raw().into_future(),
            call_state_block_hash.call_raw().into_future()
        )?;

        let block_number = sol_data::Uint::<64>::abi_decode(&state_block_number)
            .inspect_err(|err| error!("{err}: {state_block_number}"))?;
        let block_hash = sol_data::FixedBytes::<32>::abi_decode(&state_block_hash)
            .inspect_err(|err| error!("{err}: {state_block_hash}"))?;
        Ok(BlockHashAndNumber {
            number: BlockNumber(block_number),
            hash: BlockHash(StarkHash::from_bytes_be(&block_hash)),
        })
    }

    #[instrument(skip(self), err)]
    async fn events<'a>(
        &'a mut self,
        block_range: RangeInclusive<u64>,
        event_types_to_filter: &'a [&'a str],
    ) -> EthereumBaseLayerResult<Vec<L1Event>> {
        // Don't actually need mutability here, and using mut self doesn't work with async move in
        // the loop below.
        let immutable_self = &*self;
        let filter = EthEventFilter::new()
            .select(block_range.clone())
            .events(event_types_to_filter)
            .address(immutable_self.config.starknet_contract_address);

        let matching_logs = tokio::time::timeout(
            immutable_self.config.timeout_millis,
            immutable_self.contract.provider().get_logs(&filter),
        )
        .await??;

        // Debugging.
        let hashes: Vec<_> = matching_logs.iter().filter_map(|log| log.transaction_hash).collect();
        debug!("Got events in {:?}, L1 tx hashes: {:?}", block_range, hashes);
        debug!("Got events in {:?}, matching_logs: {:?}", block_range, matching_logs);

        // Each event is stamped with its block's timestamp. Logs in the same block share it, so
        // resolve it once per distinct block, and skip the fetch entirely for blocks whose logs
        // already carry `block_timestamp` from the provider. The rest are fetched with bounded
        // concurrency.
        let blocks_missing_timestamp: BTreeSet<L1BlockNumber> = matching_logs
            .iter()
            .filter(|log| log.block_timestamp.is_none())
            .filter_map(|log| log.block_number)
            .collect();

        let fetched_headers = futures::stream::iter(blocks_missing_timestamp.into_iter().map(
            |block_number| async move {
                (block_number, immutable_self.get_block_header_immutable(block_number).await)
            },
        ))
        .buffer_unordered(MAX_CONCURRENT_BLOCK_HEADER_FETCHES)
        .collect::<Vec<_>>()
        .await;

        let mut block_timestamps: BTreeMap<L1BlockNumber, BlockTimestamp> = BTreeMap::new();
        for (block_number, header) in fetched_headers {
            // A fetch error fails this range; the caller retries on the next poll. A missing header
            // leaves the block unresolved, handled below.
            if let Some(header) = header? {
                block_timestamps.insert(block_number, header.timestamp);
            }
        }

        let mut parsed_events = Vec::with_capacity(matching_logs.len());
        // Note that these errors should never happen... but since we are depending on an external
        // service to provide the logs, it is not impossible for temporary glitches to cause weird
        // data inconsistencies like a missing number or header.
        for log in matching_logs {
            let Some(block_number) = log.block_number else {
                return Err(EthereumBaseLayerError::BlockNumberMissingError(Box::new(log)));
            };
            let block_timestamp = match log.block_timestamp {
                Some(timestamp) => BlockTimestamp(timestamp),
                None => match block_timestamps.get(&block_number) {
                    Some(timestamp) => *timestamp,
                    None => {
                        return Err(EthereumBaseLayerError::BlockHeaderMissingError(Box::new(log)));
                    }
                },
            };
            match parse_event(log, block_timestamp) {
                Ok(event) => parsed_events.push(event),
                Err(error @ EthereumBaseLayerError::CalldataValueOutOfRange(_)) => {
                    warn!("Skipping event due to calldata value out of range {error:?}");
                }
                Err(error) => return Err(error),
            }
        }
        Ok(parsed_events)
    }

    #[instrument(skip(self), err)]
    async fn latest_l1_block_number(&mut self) -> EthereumBaseLayerResult<L1BlockNumber> {
        let block_number = tokio::time::timeout(
            self.config.timeout_millis,
            self.contract.provider().get_block_number(),
        )
        .await??;
        Ok(block_number)
    }

    #[instrument(skip(self), err)]
    async fn l1_block_at(
        &mut self,
        block_number: L1BlockNumber,
    ) -> EthereumBaseLayerResult<Option<L1BlockReference>> {
        let block = tokio::time::timeout(
            self.config.timeout_millis,
            self.contract.provider().get_block_by_number(block_number.into()),
        )
        .await??;

        Ok(block.map(|block| L1BlockReference {
            number: block.header.number,
            hash: L1BlockHash(block.header.hash.0),
        }))
    }

    /// Query the Ethereum base layer for the header of a block.
    #[instrument(skip(self), err)]
    async fn get_block_header(
        &mut self,
        block_number: L1BlockNumber,
    ) -> EthereumBaseLayerResult<Option<L1BlockHeader>> {
        self.get_block_header_immutable(block_number).await
    }

    async fn get_block_header_immutable(
        &self,
        block_number: L1BlockNumber,
    ) -> EthereumBaseLayerResult<Option<L1BlockHeader>> {
        let block = tokio::time::timeout(
            self.config.timeout_millis,
            self.contract.provider().get_block_by_number(block_number.into()),
        )
        .await??;
        let Some(block) = block else {
            return Ok(None);
        };
        let Some(base_fee) = block.header.base_fee_per_gas else {
            return Ok(None);
        };
        let blob_fee = match block.header.excess_blob_gas {
            Some(excess_blob_gas) if self.config.bpo2_start_block_number <= block.header.number => {
                // Fusaka BPO2 update.
                eip7840::BlobParams::bpo2().calc_blob_fee(excess_blob_gas)
            }
            Some(excess_blob_gas) if self.config.bpo1_start_block_number <= block.header.number => {
                // Fusaka BPO1 update.
                eip7840::BlobParams::bpo1().calc_blob_fee(excess_blob_gas)
            }
            Some(excess_blob_gas)
                if self.config.fusaka_no_bpo_start_block_number <= block.header.number =>
            {
                // Fusaka update.
                eip7840::BlobParams::osaka().calc_blob_fee(excess_blob_gas)
            }
            Some(excess_blob_gas) => {
                // Pectra update.
                eip7840::BlobParams::prague().calc_blob_fee(excess_blob_gas)
            }
            None => 0,
        };

        Ok(Some(L1BlockHeader {
            number: block.header.number,
            hash: L1BlockHash(block.header.hash.0),
            parent_hash: L1BlockHash(block.header.parent_hash.0),
            timestamp: block.header.timestamp.into(),
            base_fee_per_gas: base_fee.into(),
            blob_fee,
        }))
    }

    async fn get_url(&self) -> Result<Sensitive<Url>, Self::Error> {
        Ok(self.node_url.clone())
    }

    /// Rebuilds the provider on the new url.
    async fn set_provider_url(&mut self, url: Sensitive<Url>) -> Result<(), Self::Error> {
        self.contract = build_contract_instance(self.config.starknet_contract_address, url.clone());
        self.node_url = url;
        Ok(())
    }

    async fn cycle_provider_url(&mut self) -> Result<(), Self::Error> {
        let next_url = self
            .url_iterator
            .next()
            .expect("URL list was validated to be non-empty when config was loaded");
        // Rebuild the live provider on the new URL; advancing the iterator alone would leave
        // `contract` querying the previous (failed) endpoint.
        self.set_provider_url(next_url).await
    }

    async fn reset_provider_url_to_primary(&mut self) -> Result<(), Self::Error> {
        // No-op if already on the primary endpoint, to avoid a needless provider rebuild.
        if self.url_iterator.is_at_primary() {
            return Ok(());
        }
        self.url_iterator.reset_to_primary();
        self.set_provider_url(self.url_iterator.get_current_url()).await
    }

    async fn is_at_primary(&self) -> Result<bool, Self::Error> {
        Ok(self.url_iterator.is_at_primary())
    }
}

#[derive(thiserror::Error, Debug)]
pub enum EthereumBaseLayerError {
    // Built through `From`, which removes the node URL from transport errors.
    #[error(transparent)]
    Contract(alloy::contract::Error),
    #[error("{0}")]
    FeeOutOfRange(alloy::primitives::ruint::FromUintError<u128>),
    #[error("timed-out while querying the L1 base layer")]
    ProviderTimeout(#[from] Elapsed),
    // Built through `From`, which removes the node URL from transport errors.
    #[error(transparent)]
    RpcError(RpcError<TransportErrorKind>),
    #[error("{0}")]
    StarknetApiParsingError(StarknetApiError),
    #[error("calldata value exceeds felt range: {0}")]
    CalldataValueOutOfRange(U256),
    #[error(transparent)]
    TypeError(#[from] alloy::sol_types::Error),
    #[error("{0:?}")]
    UnhandledL1Event(Box<alloy::primitives::Log>),
    #[error("Block number is missing from the event")]
    BlockNumberMissingError(Box<alloy::rpc::types::Log>),
    #[error("Block header is missing from the event")]
    BlockHeaderMissingError(Box<alloy::rpc::types::Log>),
}

impl PartialEq for EthereumBaseLayerError {
    fn eq(&self, other: &Self) -> bool {
        use EthereumBaseLayerError::*;
        match self {
            Contract(this) => {
                let Contract(that) = other else { return false };
                this.to_string() == that.to_string()
            }
            FeeOutOfRange(this) => {
                let FeeOutOfRange(that) = other else { return false };
                this == that
            }
            ProviderTimeout(this) => {
                let ProviderTimeout(that) = other else { return false };
                this.to_string() == that.to_string()
            }
            RpcError(this) => {
                let RpcError(that) = other else { return false };
                this.to_string() == that.to_string()
            }
            StarknetApiParsingError(this) => {
                let StarknetApiParsingError(that) = other else { return false };
                this == that
            }
            CalldataValueOutOfRange(this) => {
                let CalldataValueOutOfRange(that) = other else { return false };
                this == that
            }
            TypeError(this) => {
                let TypeError(that) = other else { return false };
                this == that
            }
            UnhandledL1Event(this) => {
                let UnhandledL1Event(that) = other else { return false };
                this == that
            }
            BlockNumberMissingError(this) => {
                let BlockNumberMissingError(that) = other else { return false };
                this == that
            }
            BlockHeaderMissingError(this) => {
                let BlockHeaderMissingError(that) = other else { return false };
                this == that
            }
        }
    }
}

impl From<RpcError<TransportErrorKind>> for EthereumBaseLayerError {
    fn from(error: RpcError<TransportErrorKind>) -> Self {
        Self::RpcError(redact_urls_in_transport_error(error))
    }
}

impl From<alloy::contract::Error> for EthereumBaseLayerError {
    fn from(error: alloy::contract::Error) -> Self {
        match error {
            alloy::contract::Error::TransportError(error) => Self::Contract(
                alloy::contract::Error::TransportError(redact_urls_in_transport_error(error)),
            ),
            other => Self::Contract(other),
        }
    }
}

/// The HTTP client's errors carry the full node URL, and L1 providers put the API key in the URL
/// path (e.g. `https://eth-mainnet.g.alchemy.com/v2/<key>`). These errors are logged by
/// `#[instrument(err)]` and by the scrapers, so turn them into text with every URL reduced to its
/// host.
fn redact_urls_in_transport_error(
    error: RpcError<TransportErrorKind>,
) -> RpcError<TransportErrorKind> {
    match error {
        RpcError::Transport(TransportErrorKind::Custom(source)) => {
            TransportErrorKind::custom_str(&redact_urls(&error_chain_to_string(source.as_ref())))
        }
        other => other,
    }
}

/// The error's message followed by the messages of its sources, e.g. "error sending request for
/// url (...): client error (Connect): tcp connect error: Connection refused".
fn error_chain_to_string(error: &(dyn std::error::Error + 'static)) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

/// The longest URL, in bytes, that `redact_urls` reads. A longer run without whitespace is cut.
const MAX_URL_LEN: usize = 4096;

/// Replaces every http, https, ws or wss URL in `text` with its host, so credentials in the URL
/// (user info, path or query) are dropped.
///
/// A URL runs from its scheme to the next whitespace, minus trailing punctuation. A quote or
/// bracket inside it (e.g., in a password) therefore can't end it early and leave the rest, with
/// the key, in the text. Text glued to a URL without whitespace is dropped with it.
pub(crate) fn redact_urls(text: &str) -> String {
    let mut redacted = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = find_url_start(rest) {
        redacted.push_str(&rest[..start]);
        let candidate = &rest[start..];
        let end = url_end(candidate);
        match Url::parse(&candidate[..end]) {
            Ok(url) => redacted.push_str(&to_safe_string(&url)),
            Err(_) => redacted.push_str("<unparsable url>"),
        }
        rest = &candidate[end..];
    }
    redacted.push_str(rest);
    redacted
}

/// Returns the byte offset of the next http, https, ws or wss URL in `text`. Looks for "://" and
/// then at the scheme before it, so the text is scanned once however many URLs it holds.
fn find_url_start(text: &str) -> Option<usize> {
    const SCHEMES: [&str; 4] = ["https", "http", "wss", "ws"];
    let mut from = 0;
    while let Some(offset) = text[from..].find("://") {
        let separator = from + offset;
        let before = &text.as_bytes()[..separator];
        let scheme = SCHEMES.into_iter().find(|scheme| {
            before.len() >= scheme.len()
                && before[before.len() - scheme.len()..].eq_ignore_ascii_case(scheme.as_bytes())
        });
        if let Some(scheme) = scheme {
            return Some(separator - scheme.len());
        }
        from = separator + "://".len();
    }
    None
}

/// Returns where the URL at the start of `candidate` ends: at the next whitespace (or after
/// `MAX_URL_LEN` bytes), minus trailing punctuation that usually follows a URL in text.
fn url_end(candidate: &str) -> usize {
    let word_end = candidate
        .char_indices()
        .find(|(index, c)| c.is_whitespace() || *index >= MAX_URL_LEN)
        .map_or(candidate.len(), |(index, _)| index);
    candidate[..word_end]
        .trim_end_matches(|c: char| {
            matches!(c, '"' | '\'' | '(' | ')' | '<' | '>' | ',' | '.' | ';' | ']' | '}' | '`')
        })
        .len()
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct EthereumBaseLayerConfig {
    #[serde(deserialize_with = "deserialize_vec")]
    pub ordered_l1_endpoint_urls: Vec<Sensitive<Url>>,
    pub starknet_contract_address: EthereumContractAddress,
    // Note: dates of fusaka-related upgrades: https://eips.ethereum.org/EIPS/eip-7607
    // Note 2: make sure to calculate the block number as activation epoch x32.
    // The block number at which the Fusaka upgrade was deployed (not including any BPO updates).
    pub fusaka_no_bpo_start_block_number: L1BlockNumber,
    // The block number at which BPO1 update was deployed.
    pub bpo1_start_block_number: L1BlockNumber,
    // The block number at which BPO2 update was deployed.
    pub bpo2_start_block_number: L1BlockNumber,
    #[serde(deserialize_with = "deserialize_milliseconds_to_duration")]
    pub timeout_millis: Duration,
    /// The interval (seconds) after which the next base-layer access retries the primary (first)
    /// endpoint.
    #[serde(deserialize_with = "deserialize_seconds_to_duration")]
    pub retry_primary_interval_seconds: Duration,
}

impl Validate for EthereumBaseLayerConfig {
    fn validate(&self) -> Result<(), validator::ValidationErrors> {
        let mut errors = validator::ValidationErrors::new();

        // Check that the Fusaka updates are ordered chronologically.
        if self.fusaka_no_bpo_start_block_number > self.bpo1_start_block_number {
            let mut error = ValidationError::new("block_numbers_not_ordered");
            error.message =
                Some("fusaka_no_bpo_start_block_number must be <= bpo1_start_block_number".into());
            errors.add("fusaka_no_bpo_start_block_number", error);
        }

        if self.bpo1_start_block_number > self.bpo2_start_block_number {
            let mut error = ValidationError::new("block_numbers_not_ordered");
            error.message =
                Some("bpo1_start_block_number must be <= bpo2_start_block_number".into());
            errors.add("bpo1_start_block_number", error);
        }

        // Check that the URL list is not empty.
        if self.ordered_l1_endpoint_urls.is_empty() {
            let mut error = ValidationError::new("url_list_is_empty");
            error.message = Some("ordered_l1_endpoint_urls must not be empty".into());
            errors.add("ordered_l1_endpoint_urls", error);
        }

        if errors.is_empty() { Ok(()) } else { Err(errors) }
    }
}

impl SerializeConfig for EthereumBaseLayerConfig {
    fn dump(&self) -> BTreeMap<ParamPath, SerializedParam> {
        BTreeMap::from_iter([
            ser_param(
                "ordered_l1_endpoint_urls",
                &serialize_slice(
                    &self
                        .ordered_l1_endpoint_urls
                        .iter()
                        .map(|url| url.peek_secret().clone())
                        .collect::<Vec<_>>(),
                ),
                "An ordered list of URLs for communicating with Ethereum. The list is used in \
                 order, cyclically, switching if the current one is non-operational.",
                ParamPrivacyInput::Private,
            ),
            ser_param(
                "starknet_contract_address",
                &self.starknet_contract_address.to_string(),
                "Starknet contract address in ethereum.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "fusaka_no_bpo_start_block_number",
                &self.fusaka_no_bpo_start_block_number,
                "The block number at which the Fusaka upgrade was deployed (not including any BPO \
                 updates).",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "bpo1_start_block_number",
                &self.bpo1_start_block_number,
                "The block number at which BPO1 update was deployed.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "bpo2_start_block_number",
                &self.bpo2_start_block_number,
                "The block number at which BPO2 update was deployed.",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "timeout_millis",
                &self.timeout_millis.as_millis(),
                "The timeout (milliseconds) for a query of the L1 base layer",
                ParamPrivacyInput::Public,
            ),
            ser_param(
                "retry_primary_interval_seconds",
                &self.retry_primary_interval_seconds.as_secs(),
                "The interval (seconds) after which the next base-layer access retries the \
                 primary (first) endpoint.",
                ParamPrivacyInput::Public,
            ),
        ])
    }
}

impl Default for EthereumBaseLayerConfig {
    fn default() -> Self {
        let starknet_contract_address =
            "0xc662c410C0ECf747543f5bA90660f6ABeBD9C8c4".parse().unwrap();

        Self {
            ordered_l1_endpoint_urls: vec![
                "https://mainnet.infura.io/v3/YOUR_INFURA_API_KEY".parse().unwrap(),
            ],
            starknet_contract_address,
            fusaka_no_bpo_start_block_number: 0,
            bpo1_start_block_number: 0,
            bpo2_start_block_number: 0,
            timeout_millis: Duration::from_millis(1000),
            retry_primary_interval_seconds: Duration::from_secs(60),
        }
    }
}

fn build_contract_instance(
    starknet_contract_address: EthereumContractAddress,
    node_url: Sensitive<Url>,
) -> StarknetL1Contract {
    info!(
        "Building contract instance for Starknet contract address: {} and node URL: {}",
        starknet_contract_address, node_url
    );
    let l1_client = ProviderBuilder::default().connect_http(node_url.expose_secret());
    // This type is generated from `sol!` macro, and the `new` method assumes it is already
    // deployed at L1, and wraps it with a type.
    Starknet::new(starknet_contract_address, l1_client)
}
