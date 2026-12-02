import asyncio
import os
import sys
import unittest
from typing import List, Set, Tuple
from unittest.mock import Mock, patch

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "../.."))

from echonet import echonet_types

START_BLOCK = 17440000

# The echonet modules read the config on import, and the config files only exist in the echonet
# pod.
echonet_types._CONFIG_CACHE = Mock()
echonet_types._CONFIG_CACHE.blocks.start_block = START_BLOCK
echonet_types._CONFIG_CACHE.feeder.headers = {}
echonet_types._CONFIG_CACHE.block_store.max_blocks_to_keep_in_memory = 1000
echonet_types._CONFIG_CACHE.tx_sender.max_block_lead_before_pausing = 10
echonet_types._CONFIG_CACHE.tx_sender.poll_interval_seconds = 0.01
echonet_types._CONFIG_CACHE.tx_filter.blocked_senders = set()

from echonet import transaction_sender
from echonet.shared_context import SharedContext, _BlockStore, shared
from echonet.transaction_sender import HttpForwarder, SenderConfig, TransactionSenderService


def _clear_for_resync(shared_context: SharedContext) -> None:
    with patch.object(_BlockStore, "_ensure_archive_dir"), patch.object(
        _BlockStore, "write_snapshot_items_to_disk"
    ), patch("echonet.shared_context.l1_manager"):
        shared_context.clear_for_resync()


class TestTxsForwardedThroughBlock(unittest.TestCase):
    def setUp(self):
        self.shared = SharedContext()

    def test_no_block_is_forwarded_before_the_first_one(self):
        self.assertFalse(self.shared.are_block_txs_forwarded(START_BLOCK))

    def test_covers_the_marked_block_and_earlier_ones(self):
        self.shared.set_txs_forwarded_through_block(START_BLOCK + 5)

        self.assertTrue(self.shared.are_block_txs_forwarded(START_BLOCK + 4))
        self.assertTrue(self.shared.are_block_txs_forwarded(START_BLOCK + 5))
        self.assertFalse(self.shared.are_block_txs_forwarded(START_BLOCK + 6))

    def test_resync_clears_it(self):
        self.shared.set_txs_forwarded_through_block(START_BLOCK + 5)

        _clear_for_resync(self.shared)

        self.assertFalse(self.shared.are_block_txs_forwarded(START_BLOCK + 5))


def _invoke(tx_hash: str) -> dict:
    return {"transaction_hash": tx_hash, "type": "INVOKE", "sender_address": "0x1"}


def _block(timestamp: int, txs: List[dict]) -> dict:
    return {"timestamp": timestamp, "transactions": txs, "transaction_receipts": [{} for _ in txs]}


def _run_sender(end_block: int) -> None:
    config = SenderConfig(
        feeder_url="http://feeder",
        sequencer_url="http://sequencer",
        start_block=START_BLOCK,
        end_block=end_block,
    )
    asyncio.run(asyncio.wait_for(TransactionSenderService().run(config), timeout=5))


class TestSenderMarksForwardedBlocks(unittest.TestCase):
    def setUp(self):
        _clear_for_resync(shared)
        shared.set_current_start_block(START_BLOCK)

    def test_a_block_is_forwarded_once_its_last_tx_is(self):
        # The middle block is empty, so it counts as forwarded as soon as the block before it is.
        blocks = {
            START_BLOCK: [_invoke("0xa"), _invoke("0xb")],
            START_BLOCK + 1: [],
            START_BLOCK + 2: [_invoke("0xc")],
        }
        # (tx_hash, its block forwarded?, the block before it forwarded?) at each forward.
        forward_calls: List[Tuple[str, bool, bool]] = []

        async def fetch_block(_feeder, block_number, **_kwargs):
            return _block(1000 + block_number, blocks[block_number])

        async def forward(_forwarder, tx, source_block_number):
            forward_calls.append(
                (
                    tx["transaction_hash"],
                    shared.are_block_txs_forwarded(source_block_number),
                    shared.are_block_txs_forwarded(source_block_number - 1),
                )
            )

        with patch.object(
            transaction_sender, "fetch_block_transactions", fetch_block
        ), patch.object(HttpForwarder, "forward", forward), patch.object(
            transaction_sender.ResyncPolicy, "evaluate", return_value=None
        ):
            _run_sender(end_block=START_BLOCK + 2)

        self.assertEqual(
            forward_calls,
            [("0xa", False, False), ("0xb", False, False), ("0xc", False, True)],
        )
        self.assertTrue(shared.are_block_txs_forwarded(START_BLOCK + 2))

    def test_a_resync_drops_a_tx_waiting_for_the_tip(self):
        # The tx of stale_block is 12 blocks past the tip, so it waits. The resync leaves the tip
        # where it was, and the restarted sequencer holds START_BLOCK until its txs are forwarded,
        # so the tx must be dropped rather than waited on.
        stale_block = START_BLOCK + 11
        resync_block = START_BLOCK + 12
        first_epoch = shared.get_epoch()
        waiting_blocks: Set[int] = set()
        forwarded_tx_hashes: List[str] = []
        should_pause_forwarding = transaction_sender._should_pause_forwarding

        def record_waiting_block(source_block_number):
            should_pause = should_pause_forwarding(source_block_number)
            if should_pause:
                waiting_blocks.add(source_block_number)
            return should_pause

        async def fetch_block(_feeder, block_number, **_kwargs):
            if block_number == resync_block:
                while stale_block not in waiting_blocks:
                    await asyncio.sleep(0.001)
            if shared.get_epoch() == first_epoch:
                txs = [_invoke("0xstale")] if block_number == stale_block else []
            else:
                txs = [_invoke("0xnew")] if block_number == START_BLOCK else []
            return _block(1000 + block_number, txs)

        async def forward(_forwarder, tx, source_block_number):
            forwarded_tx_hashes.append(tx["transaction_hash"])

        def evaluate(_policy, **_kwargs):
            if shared.get_epoch() == first_epoch and shared.get_sender_current_block() == (
                resync_block
            ):
                return {
                    "tx_hash": "0xmismatch",
                    "failure_block_number": START_BLOCK,
                    "revert_target_block_number": START_BLOCK - 1,
                    "reason": "block_hash_mismatch",
                }
            return None

        async def execute(_executor, trigger):
            _clear_for_resync(shared)
            shared.set_current_start_block(START_BLOCK)
            return START_BLOCK

        with patch.object(
            transaction_sender, "fetch_block_transactions", fetch_block
        ), patch.object(
            transaction_sender, "_should_pause_forwarding", record_waiting_block
        ), patch.object(
            HttpForwarder, "forward", forward
        ), patch.object(
            transaction_sender.ResyncPolicy, "evaluate", evaluate
        ), patch.object(
            transaction_sender.ResyncExecutor, "execute", execute
        ):
            _run_sender(end_block=resync_block)

        self.assertEqual(forwarded_tx_hashes, ["0xnew"])
        self.assertTrue(shared.are_block_txs_forwarded(resync_block))


if __name__ == "__main__":
    unittest.main()
