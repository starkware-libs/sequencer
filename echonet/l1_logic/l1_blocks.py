import math
from dataclasses import dataclass
from typing import Optional

from echonet.constants import ETHEREUM_SECONDS_PER_SLOT
from echonet.helpers import timestamp_to_iso
from echonet.l1_logic.l1_client import L1Client
from echonet.logger import get_logger

logger = get_logger("l1_blocks")


class L1Blocks:
    @dataclass(frozen=True)
    class BlockInfo:
        number: int
        timestamp: int

    @staticmethod
    def _get_latest_block_info(client: L1Client) -> Optional["L1Blocks.BlockInfo"]:
        block_number_response = client.get_block_number()
        if not block_number_response or "result" not in block_number_response:
            logger.error("Failed to get latest L1 block number")
            return None

        block_number = int(block_number_response["result"], 16)

        timestamp = client.get_timestamp_of_block(block_number)
        if timestamp is None:
            logger.error(f"Failed to get timestamp for block {block_number}")
            return None

        return L1Blocks.BlockInfo(number=block_number, timestamp=timestamp)

    @staticmethod
    def _find_block_range(
        client: L1Client,
        search_start_timestamp: int,
        search_end_timestamp: int,
        latest_block: "L1Blocks.BlockInfo",
    ) -> Optional[tuple[int, int]]:
        """
        Returns (start_block, end_block): start_block is at or before search_start_timestamp and
        end_block is at or after search_end_timestamp, or is latest_block.number. Returns None if
        latest_block is a slot or more before the window start, or if start_block's timestamp can't
        be fetched.
        Post-merge every block takes its own 12s slot, so N blocks span at least 12 * N seconds: a
        ceil(diff / 12) step back from a newer block can't pass the target, nor can the same step
        forward from an older one. Each slot missed between the window and latest_block moves
        start_block one block earlier.
        """
        start_block = latest_block.number - math.ceil(
            (latest_block.timestamp - search_start_timestamp) / ETHEREUM_SECONDS_PER_SLOT
        )
        # A lagging RPC tip would put start_block past it, and get_logs rejects from > to.
        if start_block > latest_block.number:
            logger.error(
                f"Latest L1 block {latest_block.number} is a slot or more before the search "
                f"window start {timestamp_to_iso(search_start_timestamp)}"
            )
            return None
        start_timestamp = client.get_timestamp_of_block(start_block)
        if start_timestamp is None:
            logger.error(f"Failed to get timestamp for block {start_block}")
            return None

        end_block = start_block + math.ceil(
            (search_end_timestamp - start_timestamp) / ETHEREUM_SECONDS_PER_SLOT
        )
        return start_block, min(end_block, latest_block.number)

    @staticmethod
    def l1_event_matches_feeder_tx(l1_event: L1Client.L1Event, feeder_tx: dict) -> bool:
        """
        Compares L1Event with an L1_HANDLER feeder tx using only contract_address, entry_point_selector, nonce, and calldata.
        Transaction hashes are ignored.
        """
        if feeder_tx.get("type") != "L1_HANDLER":
            return False

        feeder_contract = hex(int(feeder_tx["contract_address"], 16))
        if l1_event.contract_address != feeder_contract:
            return False

        feeder_selector = int(feeder_tx["entry_point_selector"], 16)
        if l1_event.entry_point_selector != feeder_selector:
            return False

        feeder_nonce = int(feeder_tx["nonce"], 16)
        if l1_event.nonce != feeder_nonce:
            return False

        feeder_calldata = [int(item, 16) for item in feeder_tx["calldata"]]
        if l1_event.calldata != feeder_calldata:
            return False

        return True

    @staticmethod
    def find_l1_block_for_tx(
        feeder_tx: dict,
        l2_block_timestamp: int,
        client: L1Client,
        search_minutes_before: float = 5.5,
    ) -> Optional[int]:
        """
        Finds the L1 block number that contains the given L1 handler transaction.
        Searches backwards from l2_block_timestamp by search_minutes_before minutes (default 5.5 minutes).
        """
        if "transaction_hash" not in feeder_tx:
            logger.error("Feeder tx does not contain transaction_hash.")
            return None

        latest_block = L1Blocks._get_latest_block_info(client)
        if latest_block is None:
            return None

        search_start_timestamp = int(l2_block_timestamp - (search_minutes_before * 60))
        search_end_timestamp = l2_block_timestamp

        block_range = L1Blocks._find_block_range(
            client, search_start_timestamp, search_end_timestamp, latest_block
        )
        if block_range is None:
            return None

        start_block, end_block = block_range
        logs_response = client.get_logs(start_block, end_block)
        if logs_response is None:
            return None

        for log in logs_response.get("result", []):
            l1_event = L1Client.decode_log_response(log)

            if L1Blocks.l1_event_matches_feeder_tx(l1_event, feeder_tx):
                logger.info(
                    f"Found matching L1 tx {l1_event.l1_tx_hash}, in block: {l1_event.block_number} for L2 tx: {feeder_tx['transaction_hash']}"
                )
                return l1_event.block_number

        # Not found in this range
        logger.warning(
            f"No matching L1 block found for L2 tx: {feeder_tx['transaction_hash']} "
            f"in blocks {start_block}-{end_block} ({timestamp_to_iso(search_start_timestamp)} to "
            f"{timestamp_to_iso(search_end_timestamp)})"
        )
        return None
