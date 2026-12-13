import copy
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
sys.path.insert(0, os.path.join(os.path.dirname(__file__), "../../.."))

import unittest
from unittest.mock import Mock, patch

import requests
from test_utils import L1TestUtils

from echonet.l1_logic.l1_client import L1Client


def _http_error_response(status_code: int) -> Mock:
    response = Mock()
    response.status_code = status_code
    response.raise_for_status.side_effect = requests.HTTPError(
        f"{status_code} for url: {L1Client.L1_MAINNET_URL.format(api_key='api_key')}",
        response=response,
    )
    return response


class TestL1Client(unittest.TestCase):
    @patch("echonet.l1_logic.l1_client.requests.post")
    def test_get_logs_retries_after_exception_and_succeeds_on_second_attempt(self, mock_post):
        request_exception = requests.RequestException("some error")

        successful_response = Mock()
        successful_response.raise_for_status.return_value = None
        successful_response.json.return_value = L1TestUtils.LOGS_RPC_RESPONSE
        mock_post.side_effect = [request_exception, successful_response]

        client = L1Client(api_key="api_key")
        logs = client.get_logs(
            from_block=L1TestUtils.BLOCK_NUMBER,
            to_block=L1TestUtils.BLOCK_NUMBER,
        )

        self.assertEqual(mock_post.call_count, 2)
        self.assertEqual(logs, L1TestUtils.LOGS_RPC_RESPONSE)

    def test_get_logs_raises_on_invalid_block_range(self):
        client = L1Client(api_key="api_key")
        with self.assertRaisesRegex(
            ValueError,
            "from_block must be less than or equal to to_block",
        ):
            client.get_logs(
                from_block=11,
                to_block=10,
            )

    @patch("echonet.l1_logic.l1_client.requests.post")
    def test_get_logs_when_rpc_result_is_empty(self, mock_post):
        empty_response = L1TestUtils.logs_rpc_response_with_logs([])
        response_ok = Mock()
        response_ok.raise_for_status.return_value = None
        response_ok.json.return_value = empty_response

        mock_post.return_value = response_ok

        client = L1Client(api_key="api_key")
        logs = client.get_logs(from_block=1, to_block=1)

        self.assertEqual(mock_post.call_count, 1)
        self.assertEqual(logs, empty_response)

    @patch("echonet.l1_logic.l1_client.requests.post")
    def test_get_block_number_returns_rpc_response(self, mock_post):
        response_ok = Mock()
        response_ok.raise_for_status.return_value = None
        response_ok.json.return_value = L1TestUtils.BLOCK_NUMBER_RPC_RESPONSE
        mock_post.return_value = response_ok

        client = L1Client(api_key="api_key")
        result = client.get_block_number()

        self.assertEqual(result, L1TestUtils.BLOCK_NUMBER_RPC_RESPONSE)

    @patch("echonet.l1_logic.l1_client.time.sleep")
    @patch("echonet.l1_logic.l1_client.requests.post")
    def test_get_block_number_backs_off_through_rate_limits(self, mock_post, mock_sleep):
        rate_limited_response = _http_error_response(requests.codes.too_many_requests)
        mock_post.return_value = rate_limited_response

        client = L1Client(api_key="api_key")
        with self.assertLogs("echonet.l1_client", level="DEBUG") as captured_logs:
            result = client.get_block_number()

        self.assertIsNone(result)
        self.assertEqual(mock_post.call_count, 6)
        self.assertEqual([call.args[0] for call in mock_sleep.call_args_list], [0.5, 1, 2, 4, 4])
        self.assertFalse(any("api_key" in line for line in captured_logs.output))

    @patch("echonet.l1_logic.l1_client.time.sleep")
    @patch("echonet.l1_logic.l1_client.requests.post")
    def test_get_block_number_does_not_retry_a_client_error(self, mock_post, mock_sleep):
        mock_post.return_value = _http_error_response(requests.codes.bad_request)

        result = L1Client(api_key="api_key").get_block_number()

        self.assertIsNone(result)
        self.assertEqual(mock_post.call_count, 1)
        mock_sleep.assert_not_called()

    @patch("echonet.l1_logic.l1_client.requests.post")
    def test_get_block_by_number_retries_after_failure_and_succeeds(self, mock_post):
        request_exception = requests.RequestException("some error")

        successful_response = Mock()
        successful_response.raise_for_status.return_value = None
        successful_response.json.return_value = L1TestUtils.BLOCK_RPC_RESPONSE

        mock_post.side_effect = [request_exception, successful_response]

        client = L1Client(api_key="api_key")
        result = client.get_block_by_number(L1TestUtils.BLOCK_NUMBER)

        self.assertEqual(mock_post.call_count, 2)
        self.assertEqual(result, L1TestUtils.BLOCK_RPC_RESPONSE)

    @patch("echonet.l1_logic.l1_client.requests.post")
    def test_get_block_by_number_returns_none_when_rpc_result_is_empty(self, mock_post):
        empty_response = L1TestUtils.block_rpc_response_with_block(None)
        response_ok = Mock()
        response_ok.raise_for_status.return_value = None
        response_ok.json.return_value = empty_response

        mock_post.return_value = response_ok

        client = L1Client(api_key="api_key")
        result = client.get_block_by_number(block_number=L1TestUtils.BLOCK_NUMBER)

        self.assertEqual(mock_post.call_count, 1)
        self.assertEqual(result, empty_response)

    @patch.object(L1Client, "get_block_by_number")
    def test_get_timestamp_of_block_returns_int_timestamp(self, mock_get_block_by_number):
        mock_get_block_by_number.return_value = L1TestUtils.BLOCK_RPC_RESPONSE

        client = L1Client(api_key="api_key")
        result = client.get_timestamp_of_block(L1TestUtils.BLOCK_NUMBER)

        self.assertEqual(result, L1TestUtils.BLOCK_TIMESTAMP)
        mock_get_block_by_number.assert_called_once_with(L1TestUtils.BLOCK_NUMBER)

    @patch.object(L1Client, "get_block_by_number")
    def test_get_timestamp_of_block_returns_none_when_block_not_found(
        self, mock_get_block_by_number
    ):
        mock_get_block_by_number.return_value = None

        client = L1Client(api_key="api_key")
        result = client.get_timestamp_of_block(block_number=L1TestUtils.BLOCK_NUMBER)

        self.assertIsNone(result)

    @patch.object(L1Client, "get_block_by_number")
    def test_get_timestamp_of_block_returns_none_when_result_is_none(
        self, mock_get_block_by_number
    ):
        mock_get_block_by_number.return_value = L1TestUtils.block_rpc_response_with_block(None)

        client = L1Client(api_key="api_key")
        result = client.get_timestamp_of_block(block_number=L1TestUtils.BLOCK_NUMBER)

        self.assertIsNone(result)

    def test_decode_log_success(self):
        result = L1Client.decode_log_response(L1TestUtils.LOG)

        self.assertIsInstance(result, L1Client.L1Event)
        self.assertEqual(result, L1TestUtils.L1_EVENT)

    def test_decode_log_invalid_topics_raises_error(self):
        log = copy.deepcopy(L1TestUtils.LOG)
        log["topics"] = ["0x1", "0x2"]
        with self.assertRaisesRegex(
            ValueError, "Log has insufficient topics for LogMessageToL2 event"
        ):
            L1Client.decode_log_response(log)

    def test_decode_log_wrong_signature_raises_error(self):
        log = copy.deepcopy(L1TestUtils.LOG)
        log["topics"][0] = "0x0000000000000000000000000000000000000000000000000000000000000001"
        with self.assertRaisesRegex(ValueError, "Unhandled event signature"):
            L1Client.decode_log_response(log)


if __name__ == "__main__":
    unittest.main()
