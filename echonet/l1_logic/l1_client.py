import functools
import inspect
import time
from collections import defaultdict
from dataclasses import dataclass
from typing import Callable, Dict, List, Optional

import eth_abi
import requests

from echonet.constants import (
    LOG_MESSAGE_TO_L2_EVENT_SIGNATURE,
    STARKNET_L1_CONTRACT_ADDRESS,
)
from echonet.echonet_types import JsonObject
from echonet.helpers import rpc_response
from echonet.logger import get_logger


class L1ClientCache:
    def __init__(self):
        self.block_response_cache: dict[int, Dict] = {}
        self.logs_result_cache: defaultdict[int, list[dict]] = defaultdict(list)

    def get_block_response(self, block_number: int) -> Optional[Dict]:
        return self.block_response_cache.get(block_number)

    def set_block_response(self, block_number: int, response: Optional[Dict]) -> None:
        if response is None:
            return

        self.block_response_cache[block_number] = response

    def get_logs_result(self, from_block: int, to_block: int) -> tuple[list[dict], Optional[int]]:
        cached_logs = []
        first_missing_block = None

        for block_num in range(from_block, to_block + 1):
            logs = self.logs_result_cache.get(block_num)
            if logs is None:
                first_missing_block = block_num
                break
            cached_logs.extend(logs)

        return cached_logs, first_missing_block

    def set_logs_result(self, logs_result: list[dict]) -> None:
        for log in logs_result:
            block_number = int(log.get("blockNumber"), 16)
            self.logs_result_cache[block_number].append(log)


def _is_retryable(error: Exception) -> bool:
    """Rate limits, server errors and transport failures can clear; other HTTP errors won't."""
    if isinstance(error, requests.HTTPError) and error.response is not None:
        status_code = error.response.status_code
        return status_code == requests.codes.too_many_requests or status_code >= 500
    return True


def _describe_request_error(error: Exception) -> str:
    """Names the failure without requests' message, which repeats the URL and its API key."""
    if isinstance(error, requests.HTTPError) and error.response is not None:
        return f"HTTP {error.response.status_code}"
    return type(error).__name__


class L1Client:
    L1_MAINNET_URL = "https://eth-mainnet.g.alchemy.com/v2/{api_key}"

    @dataclass(frozen=True)
    class L1Event:
        contract_address: str
        entry_point_selector: int
        calldata: List[int]
        nonce: int
        fee: int
        l1_tx_hash: str
        block_number: int
        block_timestamp: int

    def __init__(
        self,
        api_key: str,
        timeout: int = 10,
        retries_count: int = 6,
        retry_initial_delay_seconds: float = 0.5,
        retry_max_delay_seconds: float = 4.0,
    ):
        self.api_key = api_key
        self.logger = get_logger("l1_client")
        self.timeout = timeout
        self.retries_count = retries_count
        self.retry_initial_delay_seconds = retry_initial_delay_seconds
        self.retry_max_delay_seconds = retry_max_delay_seconds
        self.rpc_url = self.L1_MAINNET_URL.format(api_key=api_key)
        self.cache = L1ClientCache()

    def _run_request_with_retry(
        self,
        request_func: Callable,
        additional_log_context: JsonObject,
    ) -> Optional[Dict]:
        caller_name = inspect.currentframe().f_back.f_code.co_name

        # Sleeps block the caller (up to ~12s with the defaults). An L1_HANDLER's block can't be
        # built without its L1 block, and a 429 usually clears within seconds.
        for attempt in range(1, self.retries_count + 1):
            try:
                response = request_func(timeout=self.timeout)
                response.raise_for_status()
                result = response.json()
                self.logger.debug(
                    f"{caller_name} succeeded on attempt {attempt}",
                    extra=additional_log_context,
                )
                return result
            except (requests.RequestException, ValueError) as error:
                self.logger.debug(
                    f"{caller_name} attempt {attempt}/{self.retries_count} failed: "
                    f"{_describe_request_error(error)}",
                    extra=additional_log_context,
                )
                if attempt == self.retries_count or not _is_retryable(error):
                    break
                time.sleep(
                    min(
                        self.retry_initial_delay_seconds * 2 ** (attempt - 1),
                        self.retry_max_delay_seconds,
                    )
                )

        self.logger.error(
            f"{caller_name} failed after {attempt} attempts, returning None",
            extra=additional_log_context,
        )

        return None

    def get_logs(self, from_block: int, to_block: int) -> Optional[Dict]:
        """
        Get logs from Ethereum using eth_getLogs RPC method.
        Caches results to avoid redundant API calls.
        INVARIANT: missing blocks are always newer.
        Tries up to retries_count times. On failure, logs an error and returns None.
        """
        if from_block > to_block:
            raise ValueError("from_block must be less than or equal to to_block")

        cached_logs, first_missing_block = self.cache.get_logs_result(from_block, to_block)
        if first_missing_block is None:
            # All blocks cached, return cached response.
            return rpc_response(cached_logs)

        payload = {
            "jsonrpc": "2.0",
            "method": "eth_getLogs",
            "params": [
                {
                    "fromBlock": hex(first_missing_block),
                    "toBlock": hex(to_block),
                    "address": STARKNET_L1_CONTRACT_ADDRESS,
                    "topics": [LOG_MESSAGE_TO_L2_EVENT_SIGNATURE],
                }
            ],
            "id": 1,
        }

        request_func = functools.partial(requests.post, self.rpc_url, json=payload)
        response = self._run_request_with_retry(
            request_func=request_func,
            additional_log_context={
                "url": self.rpc_url,
                "from_block": first_missing_block,
                "to_block": to_block,
            },
        )

        if response is None:
            if cached_logs:
                self.logger.warning(
                    "get_logs: returning partial cached logs due to eth_getLogs request failure",
                    extra={
                        "url": self.rpc_url,
                        "requested_from_block": from_block,
                        "requested_to_block": to_block,
                        "missing_from_block": first_missing_block,
                    },
                )
                return rpc_response(cached_logs)
            return None

        fetched_logs = response.get("result", [])
        self.cache.set_logs_result(fetched_logs)
        all_logs = cached_logs + fetched_logs

        return rpc_response(all_logs)

    def get_block_number(self) -> Optional[Dict]:
        """
        Get the latest block number using eth_blockNumber RPC method.
        Tries up to retries_count times. On failure, logs an error and returns None.
        """
        payload = {
            "jsonrpc": "2.0",
            "method": "eth_blockNumber",
            "params": [],
            "id": 1,
        }

        request_func = functools.partial(requests.post, self.rpc_url, json=payload)
        return self._run_request_with_retry(
            request_func=request_func,
            additional_log_context={"url": self.rpc_url},
        )

    def get_block_by_number(self, block_number: int) -> Optional[Dict]:
        """
        Get block details by block number using eth_getBlockByNumber RPC method.
        Caches results to avoid redundant API calls.
        Tries up to retries_count times. On failure, logs an error and returns None.
        """
        cached_block_response = self.cache.get_block_response(block_number)
        if cached_block_response:
            return cached_block_response

        payload = {
            "jsonrpc": "2.0",
            "method": "eth_getBlockByNumber",
            "params": [hex(block_number), False],
            "id": 1,
        }
        request_func = functools.partial(requests.post, self.rpc_url, json=payload)
        response = self._run_request_with_retry(
            request_func=request_func,
            additional_log_context={"url": self.rpc_url, "block_number": block_number},
        )
        self.cache.set_block_response(block_number, response)
        return response

    def get_timestamp_of_block(self, block_number: int) -> Optional[int]:
        """
        Get block timestamp by block number using eth_getBlockByNumber RPC method.
        Tries up to retries_count times. On failure, logs an error and returns None.
        """
        response = self.get_block_by_number(block_number)
        if response is None:
            return None

        block = response.get("result")
        if block is None:
            # Block not found
            return None

        # Timestamp is hex string, convert to int.
        return int(block["timestamp"], 16)

    @staticmethod
    def decode_log_response(log: dict) -> "L1Client.L1Event":
        """
        Decodes Ethereum log from Starknet L1 contract into DecodedLogMessageToL2 event.
        Event structure defined in: crates/papyrus_base_layer/resources/Starknet-0.10.3.4.json
        """
        if not all(
            key in log
            for key in ("topics", "data", "transactionHash", "blockTimestamp", "blockNumber")
        ):
            raise ValueError("Log is missing required fields for decoding")

        topics = log["topics"]
        if len(topics) < 4:
            raise ValueError("Log has insufficient topics for LogMessageToL2 event")
        event_signature = topics[0]
        if event_signature != LOG_MESSAGE_TO_L2_EVENT_SIGNATURE:
            raise ValueError(f"Unhandled event signature: {event_signature}")

        # Indexed params (topics): fromAddress, toAddress, selector
        from_address = hex(int(topics[1], 16))
        to_address = hex(int(topics[2], 16))
        selector = int(topics[3], 16)

        # Non-indexed params (data): payload[], nonce, fee
        data = log["data"]
        if not data.startswith("0x"):
            raise ValueError("Log data must start with '0x'")
        data_bytes = bytes.fromhex(data[2:])  # Remove 0x prefix and convert to bytes
        payload, nonce, fee = eth_abi.decode(["uint256[]", "uint256", "uint256"], data_bytes)

        # Prepend the L1 sender address to the calldata.
        calldata = [int(from_address, 16)] + list(payload)

        return L1Client.L1Event(
            contract_address=to_address,
            entry_point_selector=selector,
            calldata=calldata,
            nonce=nonce,
            fee=fee,
            l1_tx_hash=log["transactionHash"],
            block_timestamp=int(log["blockTimestamp"], 16),
            block_number=int(log["blockNumber"], 16),
        )
