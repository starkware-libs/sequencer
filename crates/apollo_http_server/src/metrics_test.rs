use apollo_gateway_types::communication::{GatewayClientError, MockGatewayClient};
use apollo_gateway_types::gateway_types::{GatewayOutput, InvokeGatewayOutput};
use apollo_infra::component_client::ClientError;
use apollo_proc_macros::unique_u16;
use metrics_exporter_prometheus::PrometheusBuilder;
use rstest::rstest;
use serde_json::json;
use starknet_api::transaction::TransactionHash;

use crate::metrics::{
    ADDED_TRANSACTIONS_DEPRECATED_ERROR,
    ADDED_TRANSACTIONS_FAILURE,
    ADDED_TRANSACTIONS_SUCCESS,
    ADDED_TRANSACTIONS_TOTAL,
};
use crate::test_utils::{
    deprecated_gateway_invoke_tx,
    rpc_invoke_tx,
    GatewayTransaction,
    HttpClientServerSetupBuilder,
    TransactionSerialization,
};

type InvalidTransaction = &'static str;

impl GatewayTransaction for InvalidTransaction {
    fn endpoint(&self) -> &str {
        "add_transaction"
    }
    fn content_type(&self) -> &str {
        "application/text"
    }
}

fn success_gateway_client_output() -> GatewayOutput {
    GatewayOutput::Invoke(InvokeGatewayOutput::new(TransactionHash::default()))
}

#[rstest]
#[case::add_deprecated_gateway_tx(unique_u16!(), deprecated_gateway_invoke_tx())]
#[case::add_rpc_tx(unique_u16!(), rpc_invoke_tx())]
#[tokio::test]
async fn add_tx_metrics_test(#[case] index: u16, #[case] tx: impl GatewayTransaction) {
    // Create a mock gateway client that returns a successful response and a failure response.
    const SUCCESS_TXS_TO_SEND: usize = 1;
    const FAILURE_TXS_TO_SEND: usize = 2;

    let mut mock_gateway_client = MockGatewayClient::new();
    // Set the successful response.
    #[expect(clippy::result_large_err)]
    mock_gateway_client
        .expect_add_tx()
        .times(SUCCESS_TXS_TO_SEND)
        .return_once(move |_| Ok(success_gateway_client_output()));
    // Set the failure response.
    #[expect(clippy::result_large_err)]
    mock_gateway_client.expect_add_tx().times(FAILURE_TXS_TO_SEND).returning(move |_| {
        Err(GatewayClientError::ClientError(ClientError::UnexpectedResponse(
            "mock response".to_string(),
        )))
    });

    // Initialize the metrics directly instead of spawning a monitoring endpoint task.
    let recorder = PrometheusBuilder::new().build_recorder();
    let _recorder_guard = metrics::set_default_local_recorder(&recorder);
    let prometheus_handle = recorder.handle();

    let http_client = HttpClientServerSetupBuilder::new(index)
        .with_mock_gateway_client(mock_gateway_client)
        .build()
        .await;

    // Send transactions to the server.
    for _ in std::iter::repeat_n((), SUCCESS_TXS_TO_SEND + FAILURE_TXS_TO_SEND) {
        http_client.add_tx(tx.clone()).await;
    }

    // Obtain and parse metrics.
    let metrics = prometheus_handle.render();

    // Ensure the metric values are as expected.
    ADDED_TRANSACTIONS_TOTAL
        .assert_eq::<usize>(&metrics, SUCCESS_TXS_TO_SEND + FAILURE_TXS_TO_SEND);
    ADDED_TRANSACTIONS_SUCCESS.assert_eq::<usize>(&metrics, SUCCESS_TXS_TO_SEND);
    ADDED_TRANSACTIONS_FAILURE.assert_eq::<usize>(&metrics, FAILURE_TXS_TO_SEND);
}

#[tokio::test]
async fn add_tx_serde_failure_metrics_test() {
    // Initialize the metrics directly instead of spawning a monitoring endpoint task.
    let recorder = PrometheusBuilder::new().build_recorder();
    let _recorder_guard = metrics::set_default_local_recorder(&recorder);
    let prometheus_handle = recorder.handle();

    let http_client = HttpClientServerSetupBuilder::new(unique_u16!()).build().await;

    // Send a transaction that fails deserialization.
    let tx: InvalidTransaction = "invalid transaction";
    http_client.add_tx(tx).await;

    // Obtain and parse metrics.
    let metrics = prometheus_handle.render();

    // Ensure the metric values are as expected.
    ADDED_TRANSACTIONS_TOTAL.assert_eq::<usize>(&metrics, 1);
    ADDED_TRANSACTIONS_SUCCESS.assert_eq::<usize>(&metrics, 0);
    ADDED_TRANSACTIONS_FAILURE.assert_eq::<usize>(&metrics, 1);
    ADDED_TRANSACTIONS_DEPRECATED_ERROR.assert_eq::<usize>(&metrics, 0);

    // Send a transaction that fails deserialization because a required field is missing. Its
    // resource bounds are valid, so it is not counted as a deprecated error.
    let mut tx_json = serde_json::to_value(deprecated_gateway_invoke_tx()).unwrap();
    tx_json.as_object_mut().unwrap().remove("sender_address").unwrap();
    http_client.add_tx(TransactionSerialization(tx_json.clone())).await;

    let metrics = prometheus_handle.render();
    ADDED_TRANSACTIONS_FAILURE.assert_eq::<usize>(&metrics, 2);
    ADDED_TRANSACTIONS_DEPRECATED_ERROR.assert_eq::<usize>(&metrics, 0);

    // Send the same transaction with the deprecated L1-gas-only resource bounds: no L1 data gas
    // bounds, and zero L2 gas bounds. It is counted as a deprecated error.
    let resource_bounds = tx_json["resource_bounds"].as_object_mut().unwrap();
    resource_bounds.remove("L1_DATA_GAS").unwrap();
    resource_bounds
        .insert("L2_GAS".to_string(), json!({"max_amount": "0x0", "max_price_per_unit": "0x0"}))
        .unwrap();
    http_client.add_tx(TransactionSerialization(tx_json)).await;

    let metrics = prometheus_handle.render();
    ADDED_TRANSACTIONS_TOTAL.assert_eq::<usize>(&metrics, 3);
    ADDED_TRANSACTIONS_SUCCESS.assert_eq::<usize>(&metrics, 0);
    ADDED_TRANSACTIONS_FAILURE.assert_eq::<usize>(&metrics, 3);
    ADDED_TRANSACTIONS_DEPRECATED_ERROR.assert_eq::<usize>(&metrics, 1);
}
